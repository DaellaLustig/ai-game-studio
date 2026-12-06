//! Núcleo del AI Game Studio Companion.

use sqlx::{
    sqlite::{
        SqliteConnectOptions,
        SqliteJournalMode,
        SqlitePoolOptions,
        SqliteSynchronous,
    },
    SqlitePool,
};
use std::{
    path::PathBuf,
    str::FromStr,
    time::Duration,
};

pub const MODULE_NAME: &str = "AI Game Studio Companion";

/// Obtiene la ubicación persistente de la base de datos.
pub fn database_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let home = std::env::var_os("HOME")
        .ok_or("No se encuentra el directorio HOME")?;

    let directory = PathBuf::from(home)
        .join(".local/share/zirukata/ai-game-studio");

    std::fs::create_dir_all(&directory)?;

    Ok(directory.join("studio.db"))
}

/// Inicializa SQLite y prepara el esquema del estudio.
pub async fn init_database() -> Result<SqlitePool, Box<dyn std::error::Error>> {
    let path = database_path()?;

    let options = SqliteConnectOptions::from_str(
        &format!("sqlite://{}", path.display())
    )?
    .create_if_missing(true)
    .journal_mode(SqliteJournalMode::Wal)
    .synchronous(SqliteSynchronous::Normal)
    .foreign_keys(true)
    .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    // Registro de versiones del esquema.
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        )
        "#
    )
    .execute(&pool)
    .await?;

    // Tabla principal de proyectos.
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
        "#
    )
    .execute(&pool)
    .await?;

    // Índice para ordenar proyectos por última modificación.
    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_projects_updated_at
        ON projects(updated_at DESC)
        "#
    )
    .execute(&pool)
    .await?;

    // Registrar la primera versión del esquema.
    sqlx::query(
        r#"
        INSERT INTO schema_migrations (version, applied_at)
        VALUES (1, unixepoch())
        ON CONFLICT(version) DO NOTHING
        "#
    )
    .execute(&pool)
    .await?;

    Ok(pool)
}
