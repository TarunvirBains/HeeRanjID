//! SQLx helpers for installing the HeeRanjID schema and generating IDs from
//! PostgreSQL.

mod error;
mod postgres;

pub use error::{GenerateError, StartupError};
pub use heeranjid::schema_shared::EarlierRanjIdsChecked;
pub use postgres::{
    FETCH_ACTIVE_NODE_SQL, FETCH_EPOCH_SQL, FETCH_NODE_SQL, GENERATE_HEERID_SQL, HeerConfig,
    HeerNode, SCHEMA_SQL, SEED_SQL, SESSION_SQL, configure_sql, fetch_active_node, fetch_epoch,
    fetch_node, generate_heerid, generate_heerids, generate_ranjid, generate_ranjid_sql,
    generate_ranjids, install_configure, install_schema, install_sql, seed_default_node,
    set_ranj_node_id, validate_epoch, validate_heer_node_id, validate_startup,
};
