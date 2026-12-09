//! Núcleo del AI Game Studio Companion y persistencia SQLite.

use sqlx::{
    Row, SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::{path::PathBuf, str::FromStr, time::Duration};

pub const MODULE_NAME: &str = "AI Game Studio Companion";

pub fn database_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home = std::env::var_os("HOME").ok_or("No se encuentra HOME")?;
    let directory = PathBuf::from(home).join(".local/share/zirukata/ai-game-studio");

    std::fs::create_dir_all(&directory)?;
    Ok(directory.join("studio.db"))
}

pub async fn init_database() -> Result<SqlitePool, Box<dyn std::error::Error>> {
    let path = database_path()?;

    let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        )
        "#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            genre TEXT NOT NULL DEFAULT '',
            platform TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        )
        "#,
    )
    .execute(&pool)
    .await?;

    let columns = sqlx::query("PRAGMA table_info(projects)")
        .fetch_all(&pool)
        .await?;
    let has_project_path = columns
        .iter()
        .any(|row| {
            matches!(
                row.try_get::<String, _>("name"),
                Ok(name) if name == "project_path"
            )
        });
    if !has_project_path {
        sqlx::query("ALTER TABLE projects ADD COLUMN project_path TEXT NOT NULL DEFAULT ''")
            .execute(&pool)
            .await?;
    }

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_projects_updated_at
        ON projects(updated_at DESC)
        "#,
    )
    .execute(&pool)
    .await?;

    // GameSpec persistente e independiente para cada proyecto.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS project_specs (
            project_id TEXT PRIMARY KEY NOT NULL,
            spec_json TEXT NOT NULL,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY(project_id) REFERENCES projects(id)
                ON DELETE CASCADE
        )
        "#,
    )
    .execute(&pool)
    .await?;

    // Artefactos generados por los agentes.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS artifacts (
            id TEXT PRIMARY KEY NOT NULL,
            project_id TEXT NOT NULL,
            kind TEXT NOT NULL,
            name TEXT NOT NULL,
            payload TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            FOREIGN KEY(project_id) REFERENCES projects(id)
                ON DELETE CASCADE
        )
        "#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_artifacts_project
        ON artifacts(project_id, updated_at DESC)
        "#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO schema_migrations (version, applied_at)
        VALUES (1, unixepoch())
        ON CONFLICT(version) DO NOTHING
        "#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO schema_migrations (version, applied_at)
        VALUES (2, unixepoch())
        ON CONFLICT(version) DO NOTHING
        "#,
    )
    .execute(&pool)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO schema_migrations (version, applied_at)
        VALUES (3, unixepoch())
        ON CONFLICT(version) DO NOTHING
        "#,
    )
    .execute(&pool)
    .await?;

    Ok(pool)
}
