use sqlx::{
    migrate::{MigrateError, Migrator},
    postgres::PgPoolOptions,
    PgPool,
};

use crate::config::DatabaseConfig;

pub(crate) mod enums;
pub(crate) mod events;
pub(crate) mod models;
pub(crate) mod pages;

const DEFAULT_MAX_CONNECTIONS: u32 = 5;

pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(DEFAULT_MAX_CONNECTIONS)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(database_url)
        .await
}

pub(crate) async fn connect_with_config(config: &DatabaseConfig) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(config.max_connections)
        .acquire_timeout(config.acquire_timeout)
        .connect(&config.url)
        .await
}

pub(crate) static MIGRATIONS: Migrator = sqlx::migrate!();

pub async fn run_migrations(pool: &PgPool) -> Result<(), MigrateError> {
    MIGRATIONS.run(pool).await
}
