# Misdated RanjIds before 0.6.0

The PostgreSQL generators up to 0.5.1 could issue a RanjId with a wrong
timestamp. Version 0.6.0 corrects them. If your database holds such IDs, correct
those too, because **the corrected generators can issue the same IDs a second
time**. An insert then fails on the primary key, or, without a unique index, two
rows share an ID.

HeerIds, SQL Server, and IDs that an application builds itself (`RanjId::new`)
are not affected.

## Is my database affected?

The error happens shortly before the timestamp reaches a multiple of 2^41 or 2^29
ticks. A tick is one unit of the configured precision. The timestamp is the time
since `heer_config.epoch` plus the `ranj_epoch_offset`.

| Precision | Without `ranj_epoch_offset` |
| :-- | :-- |
| `us` | Not affected |
| `ns` | Only by a single request for more than 65,536 IDs |
| `ps` | From about 3 years after the epoch, 1 in 200 million IDs. Before that, as `ns` |
| `fs` | From about 28 hours after the epoch, 1 in 200 million IDs. From about 32 years, 1 in 20,000 |

With an offset, every precision can be affected. What counts is the number of
ticks since the start of the timestamp:

| Ticks | Example | IDs with a wrong timestamp |
| :-- | :-- | :-- |
| below about 10^16 | | None |
| about 10^16 to 10^20 | `us`, more than 300 years | In the last two ticks before a boundary |
| about 10^20 to 10^24 | `us`, Big Bang epoch | In the last 10,995 ticks before a multiple of 2^41. For `us`, 11 ms every 25 days |
| above about 10^24 | `us`, more than 32 billion years | In the last 109,951,162 ticks. For `us`, 110 seconds every 25 days |

Most of these IDs are dated 2^41 ticks too late: 25.45 days for `us`, 37 minutes
for `ns`, 2.2 seconds for `ps`, 2.2 milliseconds for `fs`. Others are 2^29 ticks
too late, and a few almost 2^41 ticks too early.

If you are not sure, do the steps below and end with `ROLLBACK`. They list the
affected IDs.

## Upgrade with the correction

You need the scripts of the
[SQL repository](https://github.com/TarunvirBains/heeranjid-sql), which is also
the `sql` submodule here. Try the steps on a copy first, and have a backup.

1. Stop everything that generates RanjIds or writes to tables with RanjIds.
2. Find every column with a RanjId of this database, including foreign keys and
   references without a constraint. IDs inside JSON or text are not covered.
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

   SELECT * FROM pg_temp.fix_misdated_ranjids();

   \i postgres/functions/generate_ranjid.sql
   \i postgres/functions/configure.sql
   SELECT heer_configure();
   COMMIT;
   ```

   `fix_misdated_ranjids()` returns the old and the new value of each ID it
   changed. Use `ROLLBACK` in place of `COMMIT` to only look at the list.
4. Correct copies of these IDs in other systems, then start the writers with
   0.6.0.

Install `configure.sql` even if you do not call `heer_configure()` often. The old
`heer_configure()` would put the old generators back the next time it runs.

The script stops without a change if a foreign key leads to a column that you did
not list, or if its `ON UPDATE` action is `SET NULL`, `SET DEFAULT` or
`RESTRICT`. It reads every row of the listed columns, which takes in the order of
ten seconds per million rows. A corrected ID keeps its node and sequence number.

### If the corrected generators already run

Run the script as above, without the installation. A wrong ID can then only be
told apart from a right one while it is still ahead of the last position of its
node. These are the ones that a generator could repeat, so they are the important
ones. The script corrects them and prints a warning with the number of the
others. Do this only if the epoch, the offset and the precision have not changed
since the upgrade.

## Upgrade without changing IDs

If the IDs are public, or you cannot reach all copies, keep them with their wrong
timestamps and make sure that they are never issued again. Do one of these:

- Give every writer a node ID that this database has not used for RanjIds, and do
  not use the old ones again. The node ID is part of the RanjId.
- With `ns`, `ps` or `fs`: stop the writers, install the corrected generators, and
  wait one hour before you start the writers. By then the clock is past all wrong
  timestamps, which are at most 37 minutes ahead.

## Why the upgrade asks you

Version 0.6.0 changes every function that installs these generators, so that code
written for 0.5 no longer compiles or stops with an error that leads here:

| Language | 0.5 | 0.6.0 |
| :-- | :-- | :-- |
| Rust | `install_schema(db)`, `install_configure(db)` | `install_schema(db, EarlierRanjIdsChecked)`, `install_configure(db, EarlierRanjIdsChecked)` |
| Rust | `INSTALL_SQL`, `GENERATE_RANJID_SQL`, `CONFIGURE_SQL` | `install_sql(EarlierRanjIdsChecked)`, `generate_ranjid_sql(..)`, `configure_sql(..)` |
| Python | `postgres.GENERATE_RANJID`, `postgres.CONFIGURE` | `postgres.generate_ranjid_sql(earlier_ranjids_checked=True)`, `postgres.configure_sql(..)` |
| Django | `migrate` | `migrate` stops if RanjIds were issued, until `HEERANJID_EARLIER_RANJIDS_CHECKED = True` is set |
| TypeScript | `install()`, `getInstallSQL(backend)`, `getConfigureSQL(backend)` | `install("earlier-ranjids-checked")`, `getInstallSQL(backend, "earlier-ranjids-checked")`, `getConfigureSQL(..)` |
| .NET | `InstallHeeRanjId()`, `GetInstallSql()`, `GetGenerateRanjIdSql()` | The same with `EarlierRanjIds.Checked` as the first argument |

For a new database, pass the value and go on.
