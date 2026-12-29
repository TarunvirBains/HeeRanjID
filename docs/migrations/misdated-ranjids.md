# Misdated RanjIds before 0.6.0

The PostgreSQL generators up to 0.5.1 could issue a RanjId with a wrong
timestamp. Version 0.6.0 corrects them. If your database holds such IDs, act
before you upgrade, because **the corrected generators can issue the same IDs a
second time**. An insert then fails on the primary key, or, without a unique
index, two rows share an ID.

HeerIds, IDs that an application builds itself (`RanjId::new`), and SQL Server are
not affected. (SQL Server cuts off the quotient where PostgreSQL rounds it.)

## Is my database affected?

The error happens shortly before the timestamp reaches a multiple of 2^41 or 2^29
ticks. A tick is one unit of the configured precision. The timestamp is the time
since `heer_config.epoch` plus the `ranj_epoch_offset`.

Without a `ranj_epoch_offset`:

| Precision | Affected |
| :-- | :-- |
| `us` | No, if the epoch is less than 950 years ago |
| `ns` | Only by a single request for about 400,000 IDs or more, from about a year after the epoch |
| `ps` | From about 9.5 years after the epoch. Before that, only by a single request for millions of IDs |
| `fs` | From about 83 hours after the epoch. Before that, only by a single request for millions of IDs |

With an offset, every precision can be affected. What counts is the size of the
timestamp in ticks:

| Ticks | In `us` | Wrong before a multiple of 2^41 | Wrong before a multiple of 2^29 |
| :-- | :-- | :-- | :-- |
| below 3 × 10^16 | 950 years | none | none |
| from 3 × 10^16 | | the last tick | none, and the last 2 ticks from 6 × 10^16 |
| from 3 × 10^20 | 9.5 million years | the last 10,995 ticks | the last 2 ticks |
| from 3 × 10^24 | 95 billion years | the last 109,951,162 ticks | the last 2 ticks |

An epoch at the Big Bang with `us` is in the third row: the last 11 milliseconds
of every 25.45 days. If your IDs are spread evenly over time, that is about 1 in
200 million, and in the last row about 1 in 20,000. How many you have depends on
when you issue them.

Most of these IDs are dated 2^41 ticks too late: 25.45 days for `us`, 37 minutes
for `ns`, 2.2 seconds for `ps`, 2.2 milliseconds for `fs`. Others are 2^29 ticks
too late, and a few almost 2^41 ticks too early.

If your database is not affected, install 0.6.0 and pass the new argument. If it
is, choose one of the next two ways.

## Upgrade without changing IDs

This is the simpler way. The wrong timestamps stay, but those IDs are never issued
again. Do one of these:

- Give every writer a node ID that this database has not used for RanjIds, and do
  not use the old ones again. The node ID is part of the RanjId.
- With `ns`, `ps` or `fs`: stop the writers, install the corrected generators, and
  wait one hour before you start the writers. By then the clock is past all wrong
  timestamps, which are at most 37 minutes ahead.

## Upgrade and correct the IDs

The script `postgres/upgrades/fix_misdated_ranjids.sql` in the
[SQL repository](https://github.com/TarunvirBains/heeranjid-sql) (the `sql`
submodule here) gives wrong IDs the timestamp that they were meant to have. Try it
on a copy first, and have a backup.

It is careful rather than complete. It changes an ID only if one single original is
possible, and otherwise stops with an error and changes nothing. It stops for:

- an ID with several possible originals. This happens around the limits in the
  table above, and for timestamps in the first 2^41 ticks
- an ID that no old generator can have issued
- an original that is already in use, also as the wrong ID of another row
- a foreign key to a column that you did not list, or one with an `ON UPDATE`
  action other than `NO ACTION` or `CASCADE`
- tables that are partitioned or inherited, or have rules, row security, or
  enabled triggers
- generators that are not from before 0.6.0

If it stops, use the way above.

**It cannot check one thing for you:** PostgreSQL generators from before 0.6.0 must
have issued every ID in the columns that you list. Do not use the script if
corrected generators have ever run in this database, even if the old ones are back,
or if a column has IDs from another source. A right ID can look exactly like a
wrong one there, and would be changed.

1. Stop everything that generates RanjIds or writes to tables with RanjIds.
2. Find every column with a RanjId of this database, including foreign keys and
   references without a constraint. This lists the candidates:

   ```sql
   SELECT attrelid::regclass, attname FROM pg_attribute
   JOIN pg_class ON pg_class.oid = attrelid
   WHERE atttypid = 'uuid'::regtype AND relkind IN ('r', 'p') AND NOT attisdropped;
   ```

   IDs inside arrays, JSON or text are not covered.
3. Run this with `psql` in the directory of the SQL repository, as the owner of
   the tables and with the schema of HeeRanjID in `search_path`:

   ```sql
   \set ON_ERROR_STOP on
   BEGIN;
   \i postgres/upgrades/fix_misdated_ranjids.sql

   INSERT INTO ranjid_columns (table_name, column_name) VALUES
       ('events', 'id'),
       ('comments', 'event_id');
   -- Columns with descending IDs, if you have any:
   -- INSERT INTO ranjid_columns VALUES ('audit_log', 'id_desc', true);

   SELECT * FROM pg_temp.fix_misdated_ranjids(only_old_generators => true);

   \i postgres/functions/generate_ranjid.sql
   \i postgres/functions/configure.sql
   SELECT heer_configure();
   COMMIT;
   ```

   The function returns the old and the new value of each ID that it changed. Use
   `ROLLBACK` in place of `COMMIT` to only look at the list.
4. Correct copies of these IDs in other systems, then start the writers with
   0.6.0.

Install `configure.sql` in any case. The old `heer_configure()` would put the old
generators back the next time it runs.

## Why the upgrade asks you

Version 0.6.0 changes every function that installs these generators, so that code
written for 0.5 no longer compiles or stops with an error that leads here:

| Language | 0.5 | 0.6.0 |
| :-- | :-- | :-- |
| Rust | `install_schema(db)`, `install_configure(db)` | `install_schema(db, EarlierRanjIdsChecked)`, `install_configure(db, EarlierRanjIdsChecked)` |
| Rust | `INSTALL_SQL`, `GENERATE_RANJID_SQL`, `CONFIGURE_SQL` | `install_sql(EarlierRanjIdsChecked)`, `generate_ranjid_sql(..)`, `configure_sql(..)` |
| Python | `postgres.GENERATE_RANJID`, `postgres.CONFIGURE` | `postgres.generate_ranjid_sql(earlier_ranjids_checked=True)`, `postgres.configure_sql(..)` |
| Django | `migrate` | `migrate` stops at old generators until `HEERANJID_EARLIER_RANJIDS_CHECKED = True` is set |
| TypeScript | `install()`, `getInstallSQL(backend)`, `getConfigureSQL(backend)` | `install("earlier-ranjids-checked")`, `getInstallSQL(backend, "earlier-ranjids-checked")`, `getConfigureSQL(..)` |
| .NET | `InstallHeeRanjId()`, `GetInstallSql()`, `GetGenerateRanjIdSql()` | The same with `EarlierRanjIds.Checked` as the first argument |
| `psql` | `\i postgres/install.sql` | Stops at old generators until you run `SET heeranjid.earlier_ranjids_checked = 'true';` |

For a new database, pass the value and go on. The files in `postgres/functions` do
not ask.
