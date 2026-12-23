//! Shared read-only validation of the native SQLite layouts.
use rusqlite::{types::Value, Connection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqliteSchemaProblem {
    Unsupported,
    Unreadable,
}

impl From<rusqlite::Error> for SqliteSchemaProblem {
    fn from(_: rusqlite::Error) -> Self {
        Self::Unreadable
    }
}

/// Admits an unstamped database only when it is empty or already has exactly `schema`.
/// The artifact owners create their tables after this check and never alter an existing layout.
pub(crate) fn admit_unversioned(
    connection: &Connection,
    schema: &str,
) -> Result<(), SqliteSchemaProblem> {
    for stamp in ["application_id", "user_version"] {
        let value: i32 = connection.pragma_query_value(None, stamp, |row| row.get(0))?;
        if value != 0 {
            return Err(SqliteSchemaProblem::Unsupported);
        }
    }
    match validate(connection, "") {
        Err(SqliteSchemaProblem::Unsupported) => validate(connection, schema),
        empty => empty,
    }
}

/// Compares every declared object, column, index and foreign key with `schema`, which is trusted
/// adapter-owned SQL.
pub fn validate(database: &Connection, schema: &str) -> Result<(), SqliteSchemaProblem> {
    let expected = Connection::open_in_memory()?;
    expected.execute_batch(schema)?;
    if schema_objects(database)? != schema_objects(&expected)? {
        return Err(SqliteSchemaProblem::Unsupported);
    }
    for table in tables(&expected)? {
        for pragma in ["table_info", "foreign_key_list", "index_list"] {
            let query = format!("PRAGMA {pragma}({table})");
            if schema_rows(database, &query)? != schema_rows(&expected, &query)? {
                return Err(SqliteSchemaProblem::Unsupported);
            }
        }
    }
    Ok(())
}

fn tables(connection: &Connection) -> Result<Vec<String>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT GLOB 'sqlite_*' \
             ORDER BY name",
        )?
        .query_map([], |row| row.get(0))?
        .collect()
}

fn schema_objects(
    connection: &Connection,
) -> Result<Vec<(String, String, String)>, rusqlite::Error> {
    connection
        .prepare(
            "SELECT type, name, sql FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' \
             AND sql IS NOT NULL ORDER BY type, name",
        )?
        .query_map([], |row| {
            let sql: String = row.get(2)?;
            let normalized = sql
                .chars()
                .filter(|value| !value.is_ascii_whitespace())
                .map(|value| value.to_ascii_lowercase())
                .collect();
            Ok((row.get(0)?, row.get(1)?, normalized))
        })?
        .collect()
}

fn schema_rows(connection: &Connection, query: &str) -> Result<Vec<Vec<Value>>, rusqlite::Error> {
    let mut statement = connection.prepare(query)?;
    let columns = statement.column_count();
    let rows = statement.query_map([], |row| (0..columns).map(|index| row.get(index)).collect())?;
    rows.collect()
}
