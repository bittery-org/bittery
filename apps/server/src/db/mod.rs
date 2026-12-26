use std::error::Error;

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

/// What somebody can do whose Server does not start because of its database.
pub(crate) fn does_not_open(error: sqlx::Error) -> Box<dyn Error + Send + Sync> {
    match error {
        sqlx::Error::PoolTimedOut => {
            "The database does not answer. Is PostgreSQL running, and does DATABASE_URL lead to it?"
                .into()
        }
        other => other.into(),
    }
}

pub(crate) fn does_not_fit(error: MigrateError) -> Box<dyn Error + Send + Sync> {
    match error {
        MigrateError::VersionMissing(_) => "A newer release of Bittery has changed this database, and this one cannot read it. Start the newer release, or go back with a backup from before: ./bittery restore backups/…".into(),
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::{does_not_fit, does_not_open, MigrateError};

    #[test]
    fn a_database_that_does_not_answer_or_is_too_new_says_what_to_do() {
        let silent = does_not_open(sqlx::Error::PoolTimedOut).to_string();
        assert!(silent.contains("Is PostgreSQL running"), "{silent}");
        let newer = does_not_fit(MigrateError::VersionMissing(20991231000000)).to_string();
        assert!(newer.contains("./bittery restore"), "{newer}");
    }
}
