use heeranjid::Error;
use heeranjid::schema_shared::EarlierRanjIdsChecked;
use sqlx::Executor;
use sqlx::FromRow;

fn map_sql_error(err: sqlx::Error) -> crate::GenerateError {
    if let Some(db_err) = err.as_database_error() {
        let code = db_err.code();
        let message = db_err.message().to_string();
        match code.as_deref() {
            Some("50021") => return crate::GenerateError::LogicalDrift { message },
            Some("50020") => return crate::GenerateError::ClockRollback { message },
            Some("50022") => return crate::GenerateError::HardClockRollback { message },
            _ => {}
        }
    }
    crate::GenerateError::Database(err)
}

pub const SCHEMA_SQL: &str = include_str!("../sql/schema.sql");
pub const SESSION_SQL: &str = include_str!("../sql/functions/session.sql");
pub const GENERATE_HEERID_SQL: &str = include_str!("../sql/functions/generate_heerid.sql");
pub const SEED_SQL: &str = include_str!("../sql/seed.sql");
pub const FETCH_NODE_SQL: &str = include_str!("../sql/queries/fetch_node.sql");
pub const FETCH_EPOCH_SQL: &str = include_str!("../sql/queries/fetch_epoch.sql");
pub const FETCH_ACTIVE_NODE_SQL: &str = include_str!("../sql/queries/fetch_active_node.sql");

/// SQL of the `generate_ranjid()` / `generate_ranjids()` functions.
///
/// Replaces the constant `GENERATE_RANJID_SQL` of 0.5. Before you run this on an
/// existing database, read [`EarlierRanjIdsChecked`].
pub const fn generate_ranjid_sql(_: EarlierRanjIdsChecked) -> &'static str {
    include_str!("../sql/functions/generate_ranjid.sql")
}

/// SQL of the schema and all generator functions, in dependency order.
///
/// Replaces the constant `INSTALL_SQL` of 0.5. Before you run this on an
/// existing database, read [`EarlierRanjIdsChecked`].
///
/// A database that uses `heer_configure()` also needs [`configure_sql`],
/// followed by a call of `heer_configure()`. Otherwise its old `heer_configure()`
/// puts the old generators back the next time it runs.
pub const fn install_sql(_: EarlierRanjIdsChecked) -> &'static str {
    concat!(
        include_str!("../sql/schema.sql"),
        "\n",
        include_str!("../sql/functions/session.sql"),
        "\n",
        include_str!("../sql/functions/generate_heerid.sql"),
        "\n",
        include_str!("../sql/functions/generate_ranjid.sql"),
    )
}

/// SQL of the `heer_configure()` function, which bakes the epoch and precision
/// from `heer_config` into the generators.
///
/// Replaces the constant `CONFIGURE_SQL` of 0.5. `heer_configure()` installs the
/// RanjId generators, so before you run this on an existing database, read
/// [`EarlierRanjIdsChecked`].
pub const fn configure_sql(_: EarlierRanjIdsChecked) -> &'static str {
    include_str!("../sql/functions/configure.sql")
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct HeerNode {
    pub node_id: i32,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct HeerConfig {
    pub epoch: sqlx::types::time::PrimitiveDateTime,
}

pub fn validate_heer_node_id(node_id: i32) -> Result<u16, Error> {
    if !(0..=i32::from(heeranjid::HeerId::MAX_NODE_ID)).contains(&node_id) {
        return Err(Error::NodeIdOutOfRange {
            value: node_id.max(0) as u32,
            bits: heeranjid::HEER_NODE_ID_BITS,
        });
    }

    Ok(node_id as u16)
}

/// Installs the schema and the generator functions by running [`install_sql`].
///
/// Upgrading a database from before 0.6.0 replaces its RanjId generators: read
/// [`EarlierRanjIdsChecked`] first.
///
/// # Errors
///
/// Returns the error of the database, for example when the role may not create
/// tables.
pub async fn install_schema<'e, E>(
    executor: E,
    earlier_ranjids: EarlierRanjIdsChecked,
) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::raw_sql(install_sql(earlier_ranjids))
        .execute(executor)
        .await?;
    Ok(())
}

/// Installs the `heer_configure()` function by running [`configure_sql`]. It does
/// not call it.
///
/// Upgrading a database from before 0.6.0 replaces its RanjId generators: read
/// [`EarlierRanjIdsChecked`] first.
///
/// # Errors
///
/// Returns the error of the database.
pub async fn install_configure<'e, E>(
    executor: E,
    earlier_ranjids: EarlierRanjIdsChecked,
) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::raw_sql(configure_sql(earlier_ranjids))
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn fetch_node(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
) -> Result<Option<HeerNode>, sqlx::Error> {
    sqlx::query_as::<_, HeerNode>(FETCH_NODE_SQL)
        .bind(i32::from(node_id))
        .fetch_optional(executor)
        .await
}

pub async fn fetch_epoch(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
) -> Result<Option<sqlx::types::time::PrimitiveDateTime>, sqlx::Error> {
    let record = sqlx::query_as::<_, HeerConfig>(FETCH_EPOCH_SQL)
        .fetch_optional(executor)
        .await?;

    Ok(record.map(|row| row.epoch))
}

pub async fn fetch_active_node(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
) -> Result<Option<HeerNode>, sqlx::Error> {
    sqlx::query_as::<_, HeerNode>(FETCH_ACTIVE_NODE_SQL)
        .bind(i32::from(node_id))
        .fetch_optional(executor)
        .await
}

pub async fn validate_startup(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
) -> Result<HeerNode, crate::StartupError> {
    let node = fetch_active_node(executor, node_id)
        .await
        .map_err(crate::StartupError::Database)?;

    match node {
        Some(node) => Ok(node),
        None => Err(crate::StartupError::NodeNotActive(node_id)),
    }
}

pub async fn validate_epoch(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
) -> Result<sqlx::types::time::PrimitiveDateTime, crate::StartupError> {
    let epoch = fetch_epoch(executor)
        .await
        .map_err(crate::StartupError::Database)?;

    match epoch {
        Some(epoch) => Ok(epoch),
        None => Err(crate::StartupError::MissingEpoch),
    }
}

pub async fn seed_default_node<'e, E>(executor: E) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    sqlx::raw_sql(SEED_SQL).execute(executor).await?;
    Ok(())
}

pub async fn generate_heerid(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
) -> Result<heeranjid::HeerId, crate::GenerateError> {
    let raw: i64 = sqlx::query_scalar("SELECT generate_id($1)")
        .bind(i32::from(node_id))
        .fetch_one(executor)
        .await
        .map_err(map_sql_error)?;
    heeranjid::HeerId::from_i64(raw).map_err(crate::GenerateError::InvalidHeerId)
}

pub async fn generate_ranjid(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
) -> Result<heeranjid::RanjId, crate::GenerateError> {
    let uuid: uuid::Uuid = sqlx::query_scalar("SELECT generate_ranjid($1)")
        .bind(i32::from(node_id))
        .fetch_one(executor)
        .await
        .map_err(map_sql_error)?;
    heeranjid::RanjId::from_uuid(uuid).map_err(crate::GenerateError::InvalidRanjId)
}

pub async fn generate_heerids(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
    count: i32,
) -> Result<Vec<heeranjid::HeerId>, crate::GenerateError> {
    let rows: Vec<i64> = sqlx::query_scalar("SELECT id FROM generate_ids($1, $2)")
        .bind(i32::from(node_id))
        .bind(count)
        .fetch_all(executor)
        .await
        .map_err(map_sql_error)?;
    rows.into_iter()
        .map(|raw| heeranjid::HeerId::from_i64(raw).map_err(crate::GenerateError::InvalidHeerId))
        .collect()
}

pub async fn set_ranj_node_id(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT set_heer_ranj_node_id($1)")
        .bind(i32::from(node_id))
        .execute(executor)
        .await?;
    Ok(())
}

pub async fn generate_ranjids(
    executor: impl Executor<'_, Database = sqlx::Postgres>,
    node_id: u16,
    count: i32,
) -> Result<Vec<heeranjid::RanjId>, crate::GenerateError> {
    let rows: Vec<uuid::Uuid> = sqlx::query_scalar("SELECT id FROM generate_ranjids($1, $2)")
        .bind(i32::from(node_id))
        .bind(count)
        .fetch_all(executor)
        .await
        .map_err(map_sql_error)?;
    rows.into_iter()
        .map(|uuid| heeranjid::RanjId::from_uuid(uuid).map_err(crate::GenerateError::InvalidRanjId))
        .collect()
}
