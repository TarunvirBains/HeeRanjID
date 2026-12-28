//! The PostgreSQL generators split the 89-bit RanjId timestamp into three
//! parts, at multiples of 2^41 and 2^29 ticks. These tests check the split just
//! before such a multiple, where a rounded quotient gives a wrong timestamp, and
//! the script that corrects IDs with such a timestamp.
//!
//! The generators read a fixed clock here (the setting `test.now`), so every
//! tick can be chosen.

use heeranjid::{RanjId, RanjPrecision};
use heeranjid_sqlx::EarlierRanjIdsChecked;
use sqlx::{Connection, Executor, PgConnection, Row};
use uuid::Uuid;

const FIX_SQL: &str = include_str!("../../sql/postgres/upgrades/fix_misdated_ranjids.sql");

/// The clock of the generators: 2026-01-01, one day after the epoch.
const NOW_US: i64 = 1_767_225_600_000_000;
const DAY_US: i64 = 86_400_000_000;
/// A multiple of 2^41 at about 13.8 billion years in microseconds.
const BIG_BANG: u128 = 197_857_390_625 << 41;

/// Every copy of the generator SQL: name, installation, `heer_configure()`.
fn copies() -> [(&'static str, String, &'static str); 3] {
    use heeranjid::postgres_schema as core;
    let checked = EarlierRanjIdsChecked;
    [
        (
            "heeranjid",
            core::install_sql(checked).into(),
            core::configure_sql(checked),
        ),
        (
            "heeranjid-sqlx",
            heeranjid_sqlx::install_sql(checked).into(),
            heeranjid_sqlx::configure_sql(checked),
        ),
        (
            "sql submodule",
            [
                include_str!("../../sql/postgres/schema.sql"),
                include_str!("../../sql/postgres/functions/session.sql"),
                include_str!("../../sql/postgres/functions/generate_heerid.sql"),
                include_str!("../../sql/postgres/functions/generate_ranjid.sql"),
            ]
            .join("\n"),
            include_str!("../../sql/postgres/functions/configure.sql"),
        ),
    ]
}

/// The generators as they were before 0.6.0.
fn with_rounded_quotient(sql: &str) -> String {
    let old = sql
        .replace(
            "div(current_tick, 2::NUMERIC ^ 41)",
            "floor(current_tick / (2::NUMERIC ^ 41))",
        )
        .replace(
            "div(current_tick, 2::NUMERIC ^ 29)",
            "floor(current_tick / (2::NUMERIC ^ 29))",
        );
    assert_ne!(old, sql, "the generator SQL no longer splits with div()");
    old
}

struct Db {
    conn: PgConnection,
    schema: String,
}

impl Db {
    async fn new() -> Option<Self> {
        let url = std::env::var("DATABASE_URL").ok()?;
        let mut conn = PgConnection::connect(&url).await.ok()?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let schema = format!("heeranjid_split_{nanos}");
        conn.execute(format!("CREATE SCHEMA {schema}; SET search_path TO {schema}").as_str())
            .await
            .unwrap();
        Some(Self { conn, schema })
    }

    async fn run(&mut self, sql: &str) {
        if let Err(error) = sqlx::raw_sql(sql).execute(&mut self.conn).await {
            panic!("{error}\nin: {}", &sql[..sql.len().min(300)]);
        }
    }

    async fn install(&mut self, install: &str) {
        self.run(install).await;
        self.run(&format!(
            "INSERT INTO heer_nodes (node_id, name) VALUES (1, 'one'), (2, 'two'); \
             INSERT INTO heer_config (id, epoch, precision) \
             VALUES (1, to_timestamp({NOW_US} / 1000000) AT TIME ZONE 'UTC' - INTERVAL '1 day', 'us')"
        ))
        .await;
        self.fix_clock().await;
        self.set_clock(0).await;
    }

    /// Makes the installed RanjId generator read `test.now` as its clock.
    async fn fix_clock(&mut self) {
        self.run(
            "DO $$ BEGIN EXECUTE replace( \
                 pg_get_functiondef('generate_ranjids(integer, integer, boolean)'::regprocedure), \
                 'clock_timestamp()', 'current_setting(''test.now'')::timestamptz'); END $$",
        )
        .await;
    }

    /// Sets the clock to `NOW_US + us`, and forgets the position of the nodes.
    async fn set_clock(&mut self, us: i64) {
        self.run(&format!(
            "SELECT set_config('test.now', (TIMESTAMPTZ '1970-01-01 00:00:00+00' \
                 + {} * INTERVAL '1 microsecond')::text, false); \
             UPDATE heer_ranj_node_state SET last_id_time = 0, last_sequence = 0",
            NOW_US + us
        ))
        .await;
    }

    /// Chooses the epoch offset so that the unmoved clock stands at `tick_us`.
    async fn set_offset(&mut self, tick_us: u128) {
        self.run(&format!(
            "UPDATE heer_config SET ranj_epoch_offset = {tick_us}::numeric - {DAY_US}"
        ))
        .await;
    }

    async fn configure(&mut self, configure: &str, precision: &str) {
        self.run(configure).await;
        self.run(&format!("UPDATE heer_config SET precision = '{precision}'"))
            .await;
        self.run("SELECT heer_configure(true)").await;
        self.fix_clock().await;
    }

    async fn generate(&mut self, node: i32) -> RanjId {
        let id: Uuid = sqlx::query_scalar("SELECT generate_ranjid($1)")
            .bind(node)
            .fetch_one(&mut self.conn)
            .await
            .unwrap();
        RanjId::from_uuid(id).unwrap()
    }

    async fn ids(&mut self, query: &str) -> Vec<Uuid> {
        sqlx::query_scalar(query)
            .fetch_all(&mut self.conn)
            .await
            .unwrap()
    }

    async fn insert(&mut self, sql: &'static str, ids: &[Uuid]) {
        let mut query = sqlx::query(sql);
        for id in ids {
            query = query.bind(*id);
        }
        query.execute(&mut self.conn).await.unwrap();
    }

    /// Runs the correction and returns the changed IDs as (old, new).
    async fn fix(&mut self, columns: &str) -> Result<Vec<(Uuid, Uuid)>, sqlx::Error> {
        self.run(FIX_SQL).await;
        self.run(&format!(
            "TRUNCATE pg_temp.ranjid_columns; INSERT INTO ranjid_columns VALUES {columns}"
        ))
        .await;
        let rows = sqlx::query("SELECT old_id, new_id FROM pg_temp.fix_misdated_ranjids()")
            .fetch_all(&mut self.conn)
            .await?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }

    async fn drop(mut self) {
        let schema = self.schema.clone();
        self.run(&format!("DROP SCHEMA {schema} CASCADE")).await;
    }
}

/// Clock positions around the boundary, in microseconds. The wrong quotient
/// reaches back 10,995 ticks here, and 109,951,162 ticks at the largest values.
const AROUND: [i64; 12] = [
    -200_000_000,
    -109_951_163,
    -109_951_162,
    -10_996,
    -10_995,
    -5_000,
    -3,
    -2,
    -1,
    0,
    1,
    (1 << 29) - 1,
];

#[tokio::test]
async fn every_copy_splits_the_timestamp_exactly() {
    for (copy, install, configure) in copies() {
        let Some(mut db) = Db::new().await else {
            return;
        };
        db.install(&install).await;

        // The generators of a plain installation work in microseconds.
        for boundary in [
            3 << 41,
            45_000 << 41,
            90_000 << 41,
            BIG_BANG,
            ((1u128 << 48) - 1) << 41,
        ] {
            db.set_offset(boundary).await;
            for us in AROUND {
                db.set_clock(us).await;
                let id = db.generate(1).await;
                let expected = boundary.checked_add_signed(us.into()).unwrap();
                assert_eq!(id.timestamp(), expected, "{copy}, {boundary} {us:+}");
            }
        }

        // heer_configure() writes generators of its own, for each precision.
        for (name, precision) in [
            ("us", RanjPrecision::Microseconds),
            ("ns", RanjPrecision::Nanoseconds),
        ] {
            let factor = precision.to_micros_divisor();
            assert_eq!(BIG_BANG % factor, 0, "the offset is in microseconds");
            db.set_offset(BIG_BANG / factor).await;
            db.configure(configure, name).await;
            for us in AROUND {
                db.set_clock(us).await;
                let id = db.generate(1).await;
                let ticks = i128::from(us) * factor as i128;
                let expected = BIG_BANG.checked_add_signed(ticks).unwrap();
                assert_eq!(id.precision(), precision);
                assert_eq!(id.timestamp(), expected, "{copy}, {name} {us:+}");
            }
        }

        // Femtoseconds reach the affected range without any offset.
        db.run("UPDATE heer_config SET ranj_epoch_offset = 0").await;
        db.configure(configure, "fs").await;
        let us = femtosecond_clock_before_a_boundary();
        db.set_clock(us).await;
        let id = db.generate(1).await;
        assert_eq!(id.precision(), RanjPrecision::Femtoseconds);
        assert_eq!(
            id.timestamp(),
            (DAY_US + us) as u128 * 1_000_000_000,
            "{copy}"
        );
        db.drop().await;
    }
}

/// The clock moves in steps of 10^9 femtoseconds. Returns a position a few days
/// ahead at which the tick is 512 before a multiple of 2^41.
fn femtosecond_clock_before_a_boundary() -> i64 {
    // 10^9 = 5^9 * 512, so 5^9 * us + 1 has to be a multiple of 2^32.
    let odd = 5u32.pow(9);
    let mut inverse = 1u32;
    for _ in 0..5 {
        inverse = inverse.wrapping_mul(2u32.wrapping_sub(odd.wrapping_mul(inverse)));
    }
    assert_eq!(odd.wrapping_mul(inverse), 1);
    i64::from(inverse.wrapping_neg()) + 100 * (1 << 32) - DAY_US
}

/// Shows what the correction is for: the old generators misdate, and exact ones
/// repeat those IDs when the clock gets there.
#[tokio::test]
async fn a_rounded_quotient_misdates_ids_that_an_exact_split_issues_again() {
    let Some(mut db) = Db::new().await else {
        return;
    };
    let install = heeranjid_sqlx::install_sql(EarlierRanjIdsChecked);
    db.install(&with_rounded_quotient(install)).await;
    db.set_offset(BIG_BANG).await;

    db.set_clock(-5_000).await;
    let wrong = db.generate(1).await;
    assert_eq!(wrong.timestamp(), BIG_BANG - 5_000 + (1 << 41));

    db.run(heeranjid_sqlx::generate_ranjid_sql(EarlierRanjIdsChecked))
        .await;
    db.fix_clock().await;
    db.set_clock((1 << 41) - 5_000).await;
    assert_eq!(db.generate(1).await, wrong);
    db.drop().await;
}

/// Issues one ID of node 1 for each clock position with the old generators.
/// Returns the IDs as issued and as they were meant.
async fn issue(db: &mut Db, boundary: u128, clocks: &[i64]) -> Vec<(Uuid, Uuid)> {
    let mut ids = Vec::new();
    for us in clocks {
        db.set_clock(*us).await;
        let issued = db.generate(1).await;
        let meant = RanjId::new(
            boundary.checked_add_signed((*us).into()).unwrap(),
            RanjPrecision::Microseconds,
            1,
            0,
        )
        .unwrap();
        ids.push((issued.as_uuid(), meant.as_uuid()));
    }
    ids
}

#[tokio::test]
async fn the_correction_restores_the_intended_ids_and_their_references() {
    let Some(mut db) = Db::new().await else {
        return;
    };
    let install = heeranjid_sqlx::install_sql(EarlierRanjIdsChecked);
    db.install(&with_rounded_quotient(install)).await;
    db.run(heeranjid::postgres_schema::DESC_FLIP_SQL).await;
    db.run(
        "CREATE TABLE events (id uuid PRIMARY KEY, meant uuid NOT NULL, id_desc uuid UNIQUE); \
         CREATE TABLE comments (event_id uuid NOT NULL REFERENCES events, meant uuid NOT NULL); \
         CREATE TABLE likes (event_id uuid REFERENCES events ON UPDATE CASCADE \
             DEFERRABLE INITIALLY IMMEDIATE, meant uuid)",
    )
    .await;

    // The second boundary is 2^41 ticks after the first, so the right ID of its
    // -5000 is the wrong ID that the first -5000 got. The third is where the
    // lower quotient alone is wrong.
    const NEXT: i64 = 1 << 41;
    const MIDDLE: i64 = 1 << 29;
    let clocks = [
        -5_000,
        -10_996,
        -2,
        0,
        MIDDLE - 1,
        MIDDLE - 3,
        NEXT - 5_000,
        // Its right ID is the wrong ID of NEXT - 5000.
        2 * NEXT - 5_000,
        7,
    ];
    db.set_offset(BIG_BANG).await;
    let ids = issue(&mut db, BIG_BANG, &clocks).await;
    let wrong = ids.iter().filter(|(issued, meant)| issued != meant).count();
    assert_eq!(wrong, 5);
    assert_eq!(ids[6].1, ids[0].0, "the IDs of this test must meet");
    for (issued, meant) in &ids {
        for sql in [
            "INSERT INTO events VALUES ($1, $2, ranjid_to_desc($1))",
            "INSERT INTO comments VALUES ($1, $2), ($1, $2)",
            "INSERT INTO likes VALUES ($1, $2), (NULL, NULL)",
        ] {
            db.insert(sql, &[*issued, *meant]).await;
        }
    }

    db.run("BEGIN").await;
    let changed = db
        .fix(
            "('events', 'id', false), ('events', 'id_desc', true), \
              ('comments', 'event_id', false), ('likes', 'event_id', false)",
        )
        .await
        .unwrap();
    db.run(heeranjid_sqlx::generate_ranjid_sql(EarlierRanjIdsChecked))
        .await;
    db.run("COMMIT").await;

    let mut expected: Vec<_> = ids.iter().filter(|(a, b)| a != b).copied().collect();
    expected.sort();
    assert_eq!(changed, expected);
    let left = db
        .ids(
            "SELECT meant FROM events WHERE id <> meant OR id_desc <> ranjid_to_desc(meant) \
             UNION ALL SELECT meant FROM comments WHERE event_id <> meant \
             UNION ALL SELECT meant FROM likes WHERE event_id IS DISTINCT FROM meant",
        )
        .await;
    assert!(left.is_empty(), "{left:?}");

    // The foreign keys are as before.
    let deferrable: Vec<(String, bool, bool)> = sqlx::query_as(
        "SELECT conrelid::regclass::text, condeferrable, condeferred FROM pg_constraint \
         WHERE contype = 'f' AND conrelid IN ('comments'::regclass, 'likes'::regclass) ORDER BY 1",
    )
    .fetch_all(&mut db.conn)
    .await
    .unwrap();
    assert_eq!(
        deferrable,
        [
            ("comments".to_owned(), false, false),
            ("likes".to_owned(), true, false)
        ]
    );

    // The clock reaches the timestamps of the wrong IDs, and nothing collides.
    db.fix_clock().await;
    db.set_clock(3 * NEXT - 5_000).await;
    let again = db.generate(1).await.as_uuid();
    assert!(ids.iter().any(|(issued, _)| *issued == again));
    db.insert("INSERT INTO events (id, meant) VALUES ($1, $1)", &[again])
        .await;

    // A second run finds nothing that it is sure about.
    let all = "('events', 'id', false), ('events', 'id_desc', true), \
               ('comments', 'event_id', false), ('likes', 'event_id', false)";
    assert_eq!(db.fix(all).await.unwrap(), []);
    db.drop().await;
}

#[tokio::test]
async fn an_id_dated_too_early_is_corrected_too() {
    let Some(mut db) = Db::new().await else {
        return;
    };
    let install = heeranjid_sqlx::install_sql(EarlierRanjIdsChecked);
    db.install(&with_rounded_quotient(install)).await;
    let boundary = 90_000 << 41;
    db.set_offset(boundary).await;
    let ids = issue(&mut db, boundary, &[-2, -1]).await;
    let early = RanjId::from_uuid(ids[0].0).unwrap().timestamp();
    assert_eq!(early, boundary - 2 + (1 << 29) - (1 << 41));
    db.run("CREATE TABLE events (id uuid PRIMARY KEY)").await;
    for (issued, _) in &ids {
        db.insert("INSERT INTO events VALUES ($1)", &[*issued])
            .await;
    }
    let mut expected = ids.clone();
    expected.sort();
    assert_eq!(db.fix("('events', 'id')").await.unwrap(), expected);
    db.drop().await;
}

#[tokio::test]
async fn the_correction_after_the_upgrade_keeps_ids_of_the_new_generators() {
    let Some(mut db) = Db::new().await else {
        return;
    };
    let install = heeranjid_sqlx::install_sql(EarlierRanjIdsChecked);
    db.install(&with_rounded_quotient(install)).await;
    db.set_offset(BIG_BANG).await;
    db.run("CREATE TABLE events (id uuid PRIMARY KEY)").await;
    let (wrong, meant) = issue(&mut db, BIG_BANG, &[-5_000]).await[0];

    db.run(heeranjid_sqlx::generate_ranjid_sql(EarlierRanjIdsChecked))
        .await;
    db.fix_clock().await;
    // Right, although an old generator would have moved it.
    db.set_clock((1 << 29) - 1).await;
    let right = db.generate(1).await.as_uuid();
    db.insert("INSERT INTO events VALUES ($1), ($2)", &[wrong, right])
        .await;

    assert_eq!(db.fix("('events', 'id')").await.unwrap(), [(wrong, meant)]);
    let mut kept = db.ids("SELECT id FROM events ORDER BY id").await;
    kept.sort();
    let mut expected = vec![meant, right];
    expected.sort();
    assert_eq!(kept, expected);
    db.drop().await;
}

#[tokio::test]
async fn the_correction_refuses_an_incomplete_or_unsafe_list() {
    let Some(mut db) = Db::new().await else {
        return;
    };
    db.install(heeranjid_sqlx::install_sql(EarlierRanjIdsChecked))
        .await;
    db.run(
        "CREATE TABLE events (id uuid PRIMARY KEY); \
         CREATE TABLE comments (event_id uuid REFERENCES events ON UPDATE SET NULL)",
    )
    .await;
    for (columns, message) in [
        (
            "('events', 'id')",
            "comments.event_id references events.id and must be listed",
        ),
        (
            "('comments', 'event_id')",
            "events.id is referenced by comments.event_id and must be listed",
        ),
        (
            "('events', 'id'), ('comments', 'event_id')",
            "has an ON UPDATE action that cannot follow a changed ID",
        ),
    ] {
        let error = db.fix(columns).await.unwrap_err().to_string();
        assert!(error.contains(message), "{error}");
    }
    db.run("TRUNCATE pg_temp.ranjid_columns").await;
    let error = sqlx::raw_sql("SELECT * FROM pg_temp.fix_misdated_ranjids()")
        .execute(&mut db.conn)
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("list the columns to check"), "{error}");
    db.drop().await;
}
