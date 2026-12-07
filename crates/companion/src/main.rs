mod ai;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::path::PathBuf;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

const ADDRESS: &str = "127.0.0.1:8080";

// -----------------------------------------------------------------------------
// ESTADO DE LA APLICACIÓN
// -----------------------------------------------------------------------------

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
}

// -----------------------------------------------------------------------------
// MODELOS DE PROYECTOS
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct Project {
    id: String,
    name: String,
    description: String,
    genre: String,
    platform: String,
    created_at: i64,
    updated_at: i64,
}

#[derive(Debug, Deserialize)]
struct ProjectInput {
    name: String,
    description: Option<String>,
    genre: Option<String>,
    platform: Option<String>,
}

fn project_from_row(row: sqlx::sqlite::SqliteRow) -> Project {
    Project {
        id: row.get("id"),
        name: row.get("name"),
        description: row.get("description"),
        genre: row.get("genre"),
        platform: row.get("platform"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

// -----------------------------------------------------------------------------
// ERRORES
// -----------------------------------------------------------------------------

fn database_error(error: sqlx::Error) -> (StatusCode, String) {
    eprintln!("Database error: {error}");

    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Error interno de base de datos".into(),
    )
}

fn parse_id(id: &str) -> Result<String, (StatusCode, String)> {
    Uuid::parse_str(id)
        .map(|uuid| uuid.to_string())
        .map_err(|_| (StatusCode::BAD_REQUEST, "ID de proyecto no válido".into()))
}

// -----------------------------------------------------------------------------
// HEALTH CHECK
// -----------------------------------------------------------------------------

async fn health() -> &'static str {
    "AI Game Studio Companion: OK"
}

// -----------------------------------------------------------------------------
// LISTAR PROYECTOS
// GET /api/projects
// -----------------------------------------------------------------------------

async fn list_projects(
    State(state): State<AppState>,
) -> Result<Json<Vec<Project>>, (StatusCode, String)> {
    let rows = sqlx::query(
        r#"
        SELECT id, name, description, genre, platform,
               created_at, updated_at
        FROM projects
        ORDER BY updated_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(database_error)?;

    let projects = rows.into_iter().map(project_from_row).collect();

    Ok(Json(projects))
}

// -----------------------------------------------------------------------------
// CREAR PROYECTO
// POST /api/projects
// -----------------------------------------------------------------------------

async fn create_project(
    State(state): State<AppState>,
    Json(input): Json<ProjectInput>,
) -> Result<(StatusCode, Json<Project>), (StatusCode, String)> {
    let name = input.name.trim();

    if name.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "El nombre del proyecto es obligatorio".into(),
        ));
    }

    let id = Uuid::new_v4().to_string();

    let description = input.description.unwrap_or_default();
    let genre = input.genre.unwrap_or_default();
    let platform = input.platform.unwrap_or_default();

    let row = sqlx::query(
        r#"
        INSERT INTO projects (
            id, name, description, genre, platform,
            created_at, updated_at
        )
        VALUES (
            ?, ?, ?, ?, ?, unixepoch(), unixepoch()
        )
        RETURNING id, name, description, genre, platform,
                  created_at, updated_at
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(description)
    .bind(genre)
    .bind(platform)
    .fetch_one(&state.db)
    .await
    .map_err(database_error)?;

    Ok((StatusCode::CREATED, Json(project_from_row(row))))
}

// -----------------------------------------------------------------------------
// OBTENER PROYECTO
// GET /api/projects/:id
// -----------------------------------------------------------------------------

async fn get_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Project>, (StatusCode, String)> {
    let id = parse_id(&id)?;

    let row = sqlx::query(
        r#"
        SELECT id, name, description, genre, platform,
               created_at, updated_at
        FROM projects
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(database_error)?;

    match row {
        Some(row) => Ok(Json(project_from_row(row))),
        None => Err((StatusCode::NOT_FOUND, "Proyecto no encontrado".into())),
    }
}

// -----------------------------------------------------------------------------
// ACTUALIZAR PROYECTO
// PUT /api/projects/:id
// -----------------------------------------------------------------------------

async fn update_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<ProjectInput>,
) -> Result<Json<Project>, (StatusCode, String)> {
    let id = parse_id(&id)?;

    let name = input.name.trim();

    if name.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "El nombre del proyecto es obligatorio".into(),
        ));
    }

    let row = sqlx::query(
        r#"
        UPDATE projects
        SET name = ?,
            description = ?,
            genre = ?,
            platform = ?,
            updated_at = unixepoch()
        WHERE id = ?
        RETURNING id, name, description, genre, platform,
                  created_at, updated_at
        "#,
    )
    .bind(name)
    .bind(input.description.unwrap_or_default())
    .bind(input.genre.unwrap_or_default())
    .bind(input.platform.unwrap_or_default())
    .bind(id)
    .fetch_optional(&state.db)
    .await
    .map_err(database_error)?;

    match row {
        Some(row) => Ok(Json(project_from_row(row))),
        None => Err((StatusCode::NOT_FOUND, "Proyecto no encontrado".into())),
    }
}

// -----------------------------------------------------------------------------
// ELIMINAR PROYECTO
// DELETE /api/projects/:id
// -----------------------------------------------------------------------------

async fn delete_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let id = parse_id(&id)?;

    let result = sqlx::query("DELETE FROM projects WHERE id = ?")
        .bind(id)
        .execute(&state.db)
        .await
        .map_err(database_error)?;

    if result.rows_affected() == 0 {
        return Err((StatusCode::NOT_FOUND, "Proyecto no encontrado".into()));
    }

    Ok(StatusCode::NO_CONTENT)
}

// -----------------------------------------------------------------------------
// SERVIDOR
// -----------------------------------------------------------------------------

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let db = companion::init_database().await?;

    let state = AppState { db };

    let dist_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../studio/dist")
        .canonicalize()?;

    let index_file = dist_dir.join("index.html");

    if !index_file.exists() {
        return Err(format!(
            "No se encuentra {}. Ejecuta trunk build --release en crates/studio.",
            index_file.display()
        )
        .into());
    }

    let static_files = ServeDir::new(&dist_dir).not_found_service(ServeFile::new(index_file));

    // -------------------------------------------------------------------------
    // RUTAS API
    // -------------------------------------------------------------------------

    let app = Router::new()
        // Estado del servidor.
        .route("/api/health", get(health))
        // Gestión de proyectos.
        .route("/api/projects", get(list_projects).post(create_project))
        .route(
            "/api/projects/{id}",
            get(get_project).put(update_project).delete(delete_project),
        )
        // Generación de videojuegos mediante IA.
        .route(
            "/api/games/generate",
            axum::routing::post(ai::generate_game),
        )
        // Estado compartido.
        .with_state(state)
        // Aplicación web.
        .fallback_service(static_files);

    // -------------------------------------------------------------------------
    // INICIO DEL SERVIDOR
    // -------------------------------------------------------------------------

    let listener = TcpListener::bind(ADDRESS).await?;

    println!(
        r#"
                          ,'''''-._
                         ;  ,.  <> `-._
                         ;  \'   _,--'"
                        ;      (
                        ; ,   ` \
                        ;, ,     \
                        ;    |    |
                        ; |, |    |\
                       ;  |  |    | \
                       |.-\ ,\    |\ :
                       |.- `. `-. | ||
                       :.-   `-. \ ';;
                        .- ,   \;;|
                        ;   ,  |  ,\
                        ; ,    ;    \
                       ;    , /`.  , )
                    __,;,   ,'   \  ,|
              _,--''__,|   /      \  :
            ,'_,-''    | ,/        | :
           / /         | ;         ; |
          | |      __,-| |--..__,--| |---.--....___
     ___,-| |----''    / |         `._`-.          `----
           \ \        `"""             """      --
            `.`.                 --'
              `.`-._        _,             ,-     __,-
                `-.`.

    =================================================
                        ZIRUKATA
                 AI SOFTWARE ECOSYSTEM
    =================================================

                      AI GAME STUDIO

    Servidor: http://localhost:8080
    API:      http://localhost:8080/api/health

    Base de datos: SQLite + WAL
    Proveedor IA: Ollama
    Desarrollado por ZIRUKATA
    "#
    );

    axum::serve(listener, app).await?;

    Ok(())
}

// -----------------------------------------------------------------------------
// MAIN
// -----------------------------------------------------------------------------

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("serve") => serve().await,

        Some("--help") | Some("-h") | None => {
            println!("AI Game Studio Companion");
            println!();
            println!("Uso:");
            println!("  cargo run -p companion -- serve");
            Ok(())
        }

        Some(command) => {
            eprintln!("Comando desconocido: {command}");
            eprintln!("Usa --help para ver los comandos disponibles.");
            std::process::exit(1);
        }
    }
}
