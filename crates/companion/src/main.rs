mod ai;
mod projects;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use protocol::GameSpec;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

const ADDRESS: &str = "127.0.0.1:8080";

// -----------------------------------------------------------------------------
// ESTADO
// -----------------------------------------------------------------------------

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
    // Compatibilidad temporal con el Runtime antiguo.
    runtime_spec: Arc<RwLock<Option<GameSpec>>>,
}

// -----------------------------------------------------------------------------
// PROYECTOS
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
struct Project {
    id: String,
    name: String,
    description: String,
    genre: String,
    platform: String,
    #[serde(default)]
    project_path: String,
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
        project_path: row.get("project_path"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

// -----------------------------------------------------------------------------
// ERRORES Y VALIDACIONES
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

async fn project_exists(db: &SqlitePool, id: &str) -> Result<bool, (StatusCode, String)> {
    let result: Option<i64> = sqlx::query_scalar("SELECT 1 FROM projects WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await
        .map_err(database_error)?;

    Ok(result.is_some())
}

// -----------------------------------------------------------------------------
// HEALTH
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
        SELECT id, name, description, genre, platform, project_path,
               created_at, updated_at
        FROM projects
        ORDER BY updated_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(database_error)?;

    Ok(Json(rows.into_iter().map(project_from_row).collect()))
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

    let project_dir = projects::create_project_layout(&id, name, &description, &genre, &platform)
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let row = sqlx::query(
        r#"
        INSERT INTO projects (
            id, name, description, genre, platform, project_path,
            created_at, updated_at
        )
        VALUES (?, ?, ?, ?, ?, ?, unixepoch(), unixepoch())
        RETURNING id, name, description, genre, platform, project_path,
                  created_at, updated_at
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(&description)
    .bind(&genre)
    .bind(&platform)
    .bind(project_dir.to_string_lossy().as_ref())
    .fetch_one(&state.db)
    .await
    .map_err(|error| {
        let _ = std::fs::remove_dir_all(&project_dir);
        database_error(error)
    })?;

    Ok((StatusCode::CREATED, Json(project_from_row(row))))
}

// -----------------------------------------------------------------------------
// OBTENER PROYECTO
// GET /api/projects/{id}
// -----------------------------------------------------------------------------

async fn get_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Project>, (StatusCode, String)> {
    let id = parse_id(&id)?;

    let row = sqlx::query(
        r#"
        SELECT id, name, description, genre, platform, project_path,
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
        Some(row) => {
            let project = project_from_row(row);
            if !project.project_path.is_empty() {
                projects::write_project_metadata(
                    std::path::Path::new(&project.project_path),
                    &project.id,
                    &project.name,
                    &project.description,
                    &project.genre,
                    &project.platform,
                )
                .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
            }
            Ok(Json(project))
        }
        None => Err((StatusCode::NOT_FOUND, "Proyecto no encontrado".into())),
    }
}

// -----------------------------------------------------------------------------
// ACTUALIZAR PROYECTO
// PUT /api/projects/{id}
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

    let description = input.description.unwrap_or_default();
    let genre = input.genre.unwrap_or_default();
    let platform = input.platform.unwrap_or_default();

    let row = sqlx::query(
        r#"
        UPDATE projects
        SET name = ?,
            description = ?,
            genre = ?,
            platform = ?,
            updated_at = unixepoch()
        WHERE id = ?
        RETURNING id, name, description, genre, platform, project_path,
                  created_at, updated_at
        "#,
    )
    .bind(name)
    .bind(&description)
    .bind(&genre)
    .bind(&platform)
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
// DELETE /api/projects/{id}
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
// GAMESPEC POR PROYECTO
// -----------------------------------------------------------------------------

// GET /api/projects/{id}/spec
async fn get_project_spec(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<GameSpec>, (StatusCode, String)> {
    let id = parse_id(&id)?;

    if !project_exists(&state.db, &id).await? {
        return Err((StatusCode::NOT_FOUND, "Proyecto no encontrado".into()));
    }

    let row = sqlx::query("SELECT spec_json FROM project_specs WHERE project_id = ?")
        .bind(&id)
        .fetch_optional(&state.db)
        .await
        .map_err(database_error)?;

    match row {
        Some(row) => {
            let json: String = row.get("spec_json");

            let game: GameSpec = serde_json::from_str(&json).map_err(|error| {
                eprintln!("GameSpec almacenado no válido: {error}");

                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "El GameSpec almacenado no es válido".into(),
                )
            })?;

            Ok(Json(game))
        }

        None => Err((
            StatusCode::NOT_FOUND,
            "Este proyecto todavía no tiene un GameSpec guardado".into(),
        )),
    }
}

// PUT /api/projects/{id}/spec
async fn put_project_spec(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(game): Json<GameSpec>,
) -> Result<Json<GameSpec>, (StatusCode, String)> {
    let id = parse_id(&id)?;

    if !project_exists(&state.db, &id).await? {
        return Err((StatusCode::NOT_FOUND, "Proyecto no encontrado".into()));
    }

    let validation_issues = game.validate();
    if !validation_issues.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            format_game_spec_issues(&validation_issues),
        ));
    }

    let json = serde_json::to_string(&game).map_err(|error| {
        eprintln!("Error serializando GameSpec: {error}");

        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo serializar el GameSpec".into(),
        )
    })?;

    let project_path: Option<String> =
        sqlx::query_scalar("SELECT project_path FROM projects WHERE id = ?")
            .bind(&id)
            .fetch_optional(&state.db)
            .await
            .map_err(database_error)?;
    if let Some(project_path) = project_path.filter(|path| !path.is_empty()) {
        projects::write_game_spec(std::path::Path::new(&project_path), &game)
            .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error))?;
    }

    sqlx::query(
        r#"
        INSERT INTO project_specs (
            project_id, spec_json, updated_at
        )
        VALUES (?, ?, unixepoch())
        ON CONFLICT(project_id)
        DO UPDATE SET
            spec_json = excluded.spec_json,
            updated_at = unixepoch()
        "#,
    )
    .bind(&id)
    .bind(json)
    .execute(&state.db)
    .await
    .map_err(database_error)?;

    sqlx::query("UPDATE projects SET updated_at = unixepoch() WHERE id = ?")
        .bind(&id)
        .execute(&state.db)
        .await
        .map_err(database_error)?;

    Ok(Json(game))
}

// -----------------------------------------------------------------------------
// RUNTIME LEGACY: COMPATIBILIDAD TEMPORAL
// -----------------------------------------------------------------------------

// POST /api/runtime/spec
async fn publish_runtime_spec(
    State(state): State<AppState>,
    Json(game): Json<GameSpec>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let validation_issues = game.validate();
    if !validation_issues.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            format_game_spec_issues(&validation_issues),
        ));
    }

    let title = game.title.clone();

    let mut stored = state.runtime_spec.write().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo acceder al estado del runtime".to_string(),
        )
    })?;

    *stored = Some(game);

    Ok(Json(serde_json::json!({
        "ok": true,
        "message": "GameSpec publicado para el runtime",
        "title": title
    })))
}

fn format_game_spec_issues(issues: &[protocol::GameSpecIssue]) -> String {
    let details = issues
        .iter()
        .take(8)
        .map(|issue| format!("{}: {}", issue.path, issue.message))
        .collect::<Vec<_>>()
        .join("; ");
    let remaining = issues.len().saturating_sub(8);
    if remaining == 0 {
        format!("GameSpec no válido: {details}")
    } else {
        format!("GameSpec no válido: {details}; y {remaining} problema(s) más")
    }
}

// GET /api/runtime/spec
async fn get_runtime_spec(
    State(state): State<AppState>,
) -> Result<Json<GameSpec>, (StatusCode, String)> {
    let stored = state.runtime_spec.read().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "No se pudo acceder al estado del runtime".to_string(),
        )
    })?;

    match stored.clone() {
        Some(game) => Ok(Json(game)),
        None => Err((
            StatusCode::NOT_FOUND,
            "Todavía no hay ningún videojuego publicado".into(),
        )),
    }
}

// -----------------------------------------------------------------------------
// SERVIDOR
// -----------------------------------------------------------------------------

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let db = companion::init_database().await?;

    let state = AppState {
        db,
        runtime_spec: Arc::new(RwLock::new(None)),
    };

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

    let runtime_dist = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../runtime/dist")
        .canonicalize()?;

    let runtime_index = runtime_dist.join("index.html");

    if !runtime_index.exists() {
        return Err(format!(
            "No se encuentra el runtime: {}. Ejecuta trunk build en crates/runtime.",
            runtime_index.display()
        )
        .into());
    }

    let runtime_files = ServeDir::new(&runtime_dist).append_index_html_on_directories(true);

    // -------------------------------------------------------------------------
    // ROUTER
    // -------------------------------------------------------------------------

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/projects", get(list_projects).post(create_project))
        .route(
            "/api/projects/{id}",
            get(get_project).put(update_project).delete(delete_project),
        )
        .route(
            "/api/projects/{id}/spec",
            get(get_project_spec).put(put_project_spec),
        )
        .route(
            "/api/games/generate",
            axum::routing::post(ai::generate_game),
        )
        // Compatibilidad con el Runtime anterior.
        .route(
            "/api/runtime/spec",
            get(get_runtime_spec).post(publish_runtime_spec),
        )
        .with_state(state)
        .nest_service("/runtime", runtime_files)
        .fallback_service(static_files);

    // -------------------------------------------------------------------------
    // INICIO
    // -------------------------------------------------------------------------

    let listener = TcpListener::bind(ADDRESS).await?;

    println!(
        r#"
                          ,'''''-._
                         ;  ,.  <> `-._
                         ;  \'   _,--'"
                        ;      (
                        ; ,   ` \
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
