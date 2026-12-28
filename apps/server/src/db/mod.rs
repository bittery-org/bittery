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

/// Changes nothing in a database that this version cannot go on with.
pub async fn run_migrations(pool: &PgPool) -> Result<(), Box<dyn Error + Send + Sync>> {
    if has_accounts_of_before_argon2id(pool).await? {
        return Err(BEFORE_ARGON2ID.into());
    }
    let first = MIGRATIONS.iter().map(|migration| migration.version).min();
    match MIGRATIONS.run(pool).await {
        Err(MigrateError::VersionMissing(version)) if Some(version) < first => {
            Err(BEFORE_THE_FIRST_MIGRATION.into())
        }
        Err(MigrateError::VersionMissing(_)) => Err(FROM_A_NEWER_RELEASE.into()),
        result => Ok(result?),
    }
}

const BEFORE_THE_FIRST_MIGRATION: &str = "This database is from a Bittery before its first release, and this version cannot read it. Nothing in it was changed. To keep what is in it, start the version that made it, export your items there and import them into a Bittery with a new, empty database. To begin again, name an empty database in DATABASE_URL.";

/// Only the devices of a person could make the keys anew, and nobody but the first testers has such an Account.
async fn has_accounts_of_before_argon2id(pool: &PgPool) -> Result<bool, sqlx::Error> {
    let names_a_profile: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema = current_schema() AND table_name = 'user' AND column_name = 'kdf_algorithm')",
    )
    .fetch_one(pool)
    .await?;
    if !names_a_profile {
        return Ok(false);
    }
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM \"user\")")
        .fetch_one(pool)
        .await
}

const BEFORE_ARGON2ID: &str = "The accounts in this database were made by a Bittery that turned passwords into keys in an older way, and this version cannot open them. Nothing in it was changed. To keep what is in it, start the version you had before, export your items there and import them into a Bittery with a new, empty database. To begin again, name an empty database in DATABASE_URL.";

const FROM_A_NEWER_RELEASE: &str = "A newer release of Bittery has changed this database, and this one cannot read it. Start the newer release, or go back with a backup from before the update. How to do that stands here: https://bittery.com/docs/self-hosting/updating";

pub(crate) fn does_not_open(error: sqlx::Error) -> Box<dyn Error + Send + Sync> {
    match error {
        sqlx::Error::PoolTimedOut => {
            "The database does not answer. Is PostgreSQL running, and does DATABASE_URL lead to it?"
                .into()
        }
        other => other.into(),
    }
}

#[cfg(test)]
mod tests {
    use sqlx::{query, query_scalar};

    use super::*;
    use crate::test_support::with_raw_test_db;

    #[tokio::test]
    async fn a_database_from_before_the_first_migration_stays_as_it_is() {
        with_raw_test_db("before_the_first", |pool| async move {
            for statement in [
                "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL)",
                "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (0, 'fresh pandemic', true, 'x', 1), (20261225231500, 'favicon used at', true, 'x', 1)",
                "CREATE TABLE vault (id text PRIMARY KEY)",
                "INSERT INTO vault VALUES ('kept')",
            ] {
                query(statement).execute(&pool).await.unwrap();
            }

            // Every column, what is noted about the old steps, and what is in the database.
            let everything = || {
                query_scalar::<_, serde_json::Value>(
                    "SELECT jsonb_build_array((SELECT jsonb_agg(to_jsonb(c) ORDER BY table_name, ordinal_position) FROM information_schema.columns c WHERE table_schema = 'public'), (SELECT jsonb_agg(to_jsonb(m) ORDER BY version) FROM _sqlx_migrations m), (SELECT jsonb_agg(to_jsonb(v)) FROM vault v))",
                )
                .fetch_one(&pool)
            };
            let before = everything().await.unwrap();

            let refused = run_migrations(&pool).await.unwrap_err().to_string();

            assert_eq!(refused, BEFORE_THE_FIRST_MIGRATION);
            assert_eq!(everything().await.unwrap(), before);
            assert_eq!(before[1].as_array().unwrap().len(), 2);
            assert_eq!(before[2][0]["id"], "kept");
        })
        .await;
    }

    #[tokio::test]
    async fn accounts_from_before_argon2id_stay_as_they_are() {
        with_raw_test_db("before_argon2id", |pool| async move {
            for file in [
                include_str!("../../migrations/20261226000000_first.sql"),
                include_str!("../../migrations/20261226095905_file_space.sql"),
            ] {
                sqlx::raw_sql(file).execute(&pool).await.unwrap();
            }
            assert!(!has_accounts_of_before_argon2id(&pool).await.unwrap());
            query("INSERT INTO \"user\" (id, name, email, srp_salt, srp_verifier, kdf_algorithm, kdf_iterations, kdf_schema_version, public_key, encrypted_private_key) VALUES ('u', 'Lena', 'lena@example.com', 's', 'v', 'pbkdf2-sha256', 600000, 1, 'p', 'k')")
                .execute(&pool)
                .await
                .unwrap();

            let refused = run_migrations(&pool).await.unwrap_err().to_string();

            assert_eq!(refused, BEFORE_ARGON2ID);
            let kept: String = query_scalar("SELECT kdf_algorithm FROM \"user\"")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(kept, "pbkdf2-sha256");
        })
        .await;
    }

    #[tokio::test]
    async fn a_database_from_a_newer_release_says_what_to_do() {
        with_raw_test_db("newer_release", |pool| async move {
            run_migrations(&pool).await.unwrap();
            query("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (20991231000000, 'later', true, 'x', 1)")
                .execute(&pool)
                .await
                .unwrap();

            let refused = run_migrations(&pool).await.unwrap_err().to_string();

            assert_eq!(refused, FROM_A_NEWER_RELEASE);
        })
        .await;
    }

    #[test]
    fn a_database_that_does_not_answer_says_what_to_do() {
        let silent = does_not_open(sqlx::Error::PoolTimedOut).to_string();
        assert!(silent.contains("Is PostgreSQL running"), "{silent}");
    }

    #[tokio::test]
    async fn an_empty_database_gets_everything_once() {
        with_raw_test_db("empty_database", |pool| async move {
            for _ in 0..2 {
                run_migrations(&pool).await.unwrap();
            }
            let histories: i64 = query_scalar("SELECT count(*) FROM sync_history")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(histories, 1);
        })
        .await;
    }
}
