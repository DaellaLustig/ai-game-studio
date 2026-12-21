use protocol::GameSpec;
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub fn projects_root() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME").ok_or("No se encuentra la variable HOME")?;
    let root = PathBuf::from(home).join("AI-Game-Studio-Projects");
    fs::create_dir_all(&root).map_err(|error| {
        format!(
            "No se pudo crear el directorio raíz de proyectos {}: {error}",
            root.display()
        )
    })?;
    Ok(root)
}

pub fn project_slug(name: &str) -> Result<String, String> {
    let slug: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else if matches!(character, '-' | '_' | ' ') {
                '-'
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");

    if slug.is_empty() {
        return Err("El nombre del proyecto no contiene caracteres válidos".into());
    }

    if slug.len() > 60 {
        return Ok(slug[..60].trim_end_matches('-').to_string());
    }

    Ok(slug)
}

pub fn create_project_layout(
    id: &str,
    name: &str,
    description: &str,
    genre: &str,
    platform: &str,
) -> Result<PathBuf, String> {
    let root = projects_root()?;
    let slug = project_slug(name)?;
    let suffix: String = id
        .chars()
        .filter(|character| *character != '-')
        .take(8)
        .collect();
    let directory_name = format!("{slug}-{suffix}");
    let project_dir = root.join(directory_name);

    if project_dir.exists() {
        return Err(format!(
            "Ya existe el directorio de proyecto: {}",
            project_dir.display()
        ));
    }

    fs::create_dir(&project_dir).map_err(|error| {
        format!(
            "No se pudo crear el directorio del proyecto {}: {error}",
            project_dir.display()
        )
    })?;

    let create_result = (|| -> Result<(), String> {
        for directory in ["assets", "scenes", "scripts", "tests"] {
            fs::create_dir(project_dir.join(directory)).map_err(|error| {
                format!(
                    "No se pudo crear el directorio {}: {error}",
                    project_dir.join(directory).display()
                )
            })?;
        }

        let project_json = json!({
            "id": id,
            "name": name,
            "description": description,
            "genre": genre,
            "platform": platform,
            "project_path": project_dir.to_string_lossy()
        });
        fs::write(
            project_dir.join("project.json"),
            serde_json::to_string_pretty(&project_json)
                .map_err(|error| format!("No se pudo serializar project.json: {error}"))?,
        )
        .map_err(|error| format!("No se pudo crear project.json: {error}"))?;

        let readme = format!(
            "# {name}\n\n{description}\n\n- Género: {genre}\n- Plataforma: {platform}\n- ID: {id}\n\nProyecto administrado por ZIRUKATA AI GAME STUDIO.\n"
        );
        fs::write(project_dir.join("README.md"), readme)
            .map_err(|error| format!("No se pudo crear README.md: {error}"))?;

        initialize_git_repository(&project_dir)?;
        Ok(())
    })();

    if let Err(error) = create_result {
        if project_dir.exists() {
            let _ = fs::remove_dir_all(&project_dir);
        }
        return Err(error);
    }

    Ok(project_dir)
}

fn initialize_git_repository(project_dir: &Path) -> Result<(), String> {
    let init = Command::new("git")
        .args(["init", "-b", "main"])
        .current_dir(project_dir)
        .output()
        .map_err(|error| format!("No se pudo ejecutar Git init: {error}"))?;
    if !init.status.success() {
        run_git(project_dir, &["init"])?;
        run_git(project_dir, &["checkout", "-B", "main"])?;
    }

    run_git(
        project_dir,
        &["config", "user.name", "ZIRUKATA AI Game Studio"],
    )?;
    run_git(
        project_dir,
        &["config", "user.email", "studio@zirukata.local"],
    )?;
    run_git(project_dir, &["add", "."])?;

    let status = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(project_dir)
        .output()
        .map_err(|error| format!("No se pudo comprobar el estado Git: {error}"))?;
    if !status.status.success() {
        return Err("No se pudo comprobar el estado inicial del repositorio Git".into());
    }

    run_git(project_dir, &["commit", "-m", "Initial project structure"])?;
    Ok(())
}

pub fn write_project_metadata(
    project_dir: &Path,
    id: &str,
    name: &str,
    description: &str,
    genre: &str,
    platform: &str,
) -> Result<(), String> {
    let project_json = json!({
        "id": id,
        "name": name,
        "description": description,
        "genre": genre,
        "platform": platform,
        "project_path": project_dir.to_string_lossy()
    });
    fs::write(
        project_dir.join("project.json"),
        serde_json::to_string_pretty(&project_json)
            .map_err(|error| format!("No se pudo serializar project.json: {error}"))?,
    )
    .map_err(|error| format!("No se pudo actualizar project.json: {error}"))?;

    let readme = format!(
        "# {name}\n\n{description}\n\n- Género: {genre}\n- Plataforma: {platform}\n- ID: {id}\n\nProyecto administrado por ZIRUKATA AI GAME STUDIO.\n"
    );
    fs::write(project_dir.join("README.md"), readme)
        .map_err(|error| format!("No se pudo actualizar README.md: {error}"))
}

pub fn write_game_spec(project_dir: &Path, game: &GameSpec) -> Result<(), String> {
    let json = serde_json::to_string_pretty(game)
        .map_err(|error| format!("No se pudo serializar game-spec.json: {error}"))?;
    fs::write(project_dir.join("game-spec.json"), json)
        .map_err(|error| format!("No se pudo escribir game-spec.json: {error}"))?;

    let scripts_dir = project_dir.join("scripts");
    fs::create_dir_all(&scripts_dir)
        .map_err(|error| format!("No se pudo crear scripts/: {error}"))?;
    let rust_source = generated_rust_source(game)?;
    fs::write(scripts_dir.join("generated_game.rs"), rust_source)
        .map_err(|error| format!("No se pudo escribir scripts/generated_game.rs: {error}"))?;

    run_git(
        project_dir,
        &["add", "game-spec.json", "scripts/generated_game.rs"],
    )?;

    let status = Command::new("git")
        .args([
            "status",
            "--porcelain",
            "--",
            "game-spec.json",
            "scripts/generated_game.rs",
        ])
        .current_dir(project_dir)
        .output()
        .map_err(|error| format!("No se pudo comprobar game-spec.json en Git: {error}"))?;
    if status.status.success() && !status.stdout.is_empty() {
        run_git(project_dir, &["commit", "-m", "Generate Rust game source"])?;
    }
    Ok(())
}

fn generated_rust_source(game: &GameSpec) -> Result<String, String> {
    let spec_json = serde_json::to_string(game)
        .map_err(|error| format!("No se pudo serializar el GameSpec para Rust: {error}"))?;
    let quoted_spec = serde_json::to_string(&spec_json)
        .map_err(|error| format!("No se pudo escapar el GameSpec para Rust: {error}"))?;
    let is_2048 = game.mechanics.iter().any(|mechanic| {
        mechanic
            .rules
            .get("mode")
            .and_then(serde_json::Value::as_str)
            == Some("2048")
    });
    let mut source = format!(
        "//! Código Rust generado por AI Game Studio.\n//! El Runtime interpreta GAME_SPEC_JSON; la lógica específica vive debajo.\n\n"
    );
    source.push_str(&format!(
        "pub const GAME_TITLE: &str = {:?};\npub const GAME_SPEC_JSON: &str = {};\n\n",
        game.title, quoted_spec
    ));
    if is_2048 {
        source.push_str(include_str!("../templates/2048.rs"));
    } else {
        source.push_str(
            "/// El Runtime Bevy consume GAME_SPEC_JSON para construir este juego.\npub fn game_title() -> &'static str { GAME_TITLE }\n",
        );
    }
    Ok(source)
}

fn run_git(project_dir: &Path, args: &[&str]) -> Result<bool, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(project_dir)
        .output()
        .map_err(|error| format!("No se pudo ejecutar Git: {error}"))?;

    if output.status.success() {
        Ok(true)
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!(
            "Git {} falló{}",
            args.first().copied().unwrap_or("comando"),
            if message.is_empty() {
                String::new()
            } else {
                format!(": {message}")
            }
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_slug_is_safe_and_limited() {
        assert_eq!(
            project_slug(" Mi primer videojuego ").unwrap(),
            "mi-primer-videojuego"
        );
        assert!(
            project_slug("../../x")
                .unwrap()
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
        );
        assert!(project_slug("!!!").is_err());
    }
}
