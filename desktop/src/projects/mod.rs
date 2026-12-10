pub mod commands;

use crate::db::{new_id, now};
use crate::error::{AppError, AppResult};
use crate::settings::SettingsStore;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
    pub description: String,
    pub is_default: bool,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub created_at: String,
    pub updated_at: String,
    /// Notes actives (ni archivees ni en corbeille).
    pub note_count: i64,
    /// Taches ouvertes (ni terminees, ni annulees, ni supprimees).
    pub task_count: i64,
}

const SELECT: &str = "SELECT p.id, p.name, p.color, p.icon, p.description, p.is_default, p.is_favorite, p.is_archived,
    p.created_at, p.updated_at,
    (SELECT count(*) FROM notes n WHERE n.project_id = p.id AND n.deleted_at IS NULL AND n.archived_at IS NULL) AS note_count,
    (SELECT count(*) FROM tasks t WHERE t.project_id = p.id AND t.deleted_at IS NULL AND t.status NOT IN ('done','cancelled')) AS task_count
    FROM projects p";

pub const MAX_FAVORITES: i64 = 9;
const PALETTE: [&str; 8] = ["#6366f1", "#0ea5e9", "#10b981", "#f59e0b", "#ef4444", "#ec4899", "#8b5cf6", "#14b8a6"];
pub const STATUS_KEYS: [&str; 6] = ["proposed", "todo", "in_progress", "blocked", "done", "cancelled"];

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct NewProject {
    pub name: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct ProjectPatch {
    pub name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub is_favorite: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum DeleteMode {
    /// Notes et taches vont a la corbeille.
    Trash,
    /// Notes et taches sont deplacees vers un autre projet.
    MoveTo { project_id: String },
}

fn clean_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 80 {
        return Err(AppError::invalid("project name must be 1..80 characters"));
    }
    Ok(n.to_string())
}

pub async fn list(db: &SqlitePool, include_archived: bool) -> AppResult<Vec<Project>> {
    let sql = format!(
        "{SELECT} WHERE p.deleted_at IS NULL {} ORDER BY p.is_default DESC, p.is_favorite DESC, p.name COLLATE NOCASE",
        if include_archived { "" } else { "AND p.is_archived = 0" }
    );
    Ok(sqlx::query_as(&sql).fetch_all(db).await?)
}

pub async fn get(db: &SqlitePool, id: &str) -> AppResult<Project> {
    sqlx::query_as(&format!("{SELECT} WHERE p.id = ? AND p.deleted_at IS NULL"))
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("project {id}")))
}

pub async fn get_default(db: &SqlitePool) -> AppResult<Project> {
    Ok(sqlx::query_as(&format!("{SELECT} WHERE p.is_default = 1")).fetch_one(db).await?)
}

/// Projet de destination des captures (F-CAP-05) : selection du widget si encore valide, sinon defaut.
pub async fn selected_project_id(db: &SqlitePool, settings: &SettingsStore) -> AppResult<String> {
    let sel: String = settings.get("widget.selected_project_id");
    if !sel.is_empty() {
        let ok: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM projects WHERE id = ? AND is_archived = 0 AND deleted_at IS NULL",
        )
        .bind(&sel)
        .fetch_optional(db)
        .await?;
        if ok.is_some() {
            return Ok(sel);
        }
    }
    Ok(get_default(db).await?.id)
}

pub async fn create(db: &SqlitePool, p: NewProject) -> AppResult<Project> {
    let name = clean_name(&p.name)?;
    let id = new_id();
    let ts = now();
    let mut tx = db.begin().await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM projects").fetch_one(&mut *tx).await?;
    let color = p.color.unwrap_or_else(|| PALETTE[count as usize % PALETTE.len()].to_string());
    sqlx::query("INSERT INTO projects (id, name, color, icon, description, created_at, updated_at) VALUES (?,?,?,?,?,?,?)")
        .bind(&id)
        .bind(&name)
        .bind(color)
        .bind(p.icon.unwrap_or_else(|| "folder".into()))
        .bind(p.description.unwrap_or_default())
        .bind(&ts)
        .bind(&ts)
        .execute(&mut *tx)
        .await?;
    for (pos, key) in STATUS_KEYS.iter().enumerate() {
        sqlx::query("INSERT INTO kanban_columns (id, project_id, status_key, position) VALUES (?,?,?,?)")
            .bind(new_id())
            .bind(&id)
            .bind(key)
            .bind(pos as i64)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    get(db, &id).await
}

pub async fn update(db: &SqlitePool, id: &str, patch: ProjectPatch) -> AppResult<Project> {
    let cur = get(db, id).await?;
    let name = match &patch.name {
        Some(n) => clean_name(n)?,
        None => cur.name.clone(),
    };
    let fav = patch.is_favorite.unwrap_or(cur.is_favorite);
    if fav && !cur.is_favorite {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM projects WHERE is_favorite = 1 AND deleted_at IS NULL")
            .fetch_one(db)
            .await?;
        if n >= MAX_FAVORITES {
            return Err(AppError::invalid(format!("at most {MAX_FAVORITES} favorite projects")));
        }
    }
    sqlx::query("UPDATE projects SET name=?, color=?, icon=?, description=?, is_favorite=?, updated_at=? WHERE id=?")
        .bind(name)
        .bind(patch.color.unwrap_or(cur.color))
        .bind(patch.icon.unwrap_or(cur.icon))
        .bind(patch.description.unwrap_or(cur.description))
        .bind(fav)
        .bind(now())
        .bind(id)
        .execute(db)
        .await?;
    get(db, id).await
}

pub async fn set_archived(db: &SqlitePool, id: &str, archived: bool) -> AppResult<Project> {
    let cur = get(db, id).await?;
    if cur.is_default && archived {
        return Err(AppError::invalid("the default project cannot be archived"));
    }
    // Un projet archive ne reste pas favori (les favoris servent aux touches 1-9).
    sqlx::query("UPDATE projects SET is_archived=?, is_favorite = CASE WHEN ? THEN 0 ELSE is_favorite END, updated_at=? WHERE id=?")
        .bind(archived)
        .bind(archived)
        .bind(now())
        .bind(id)
        .execute(db)
        .await?;
    get(db, id).await
}

pub async fn delete(db: &SqlitePool, id: &str, mode: DeleteMode) -> AppResult<()> {
    let cur = get(db, id).await?;
    if cur.is_default {
        return Err(AppError::invalid("the default project cannot be deleted"));
    }
    if let DeleteMode::MoveTo { project_id: target } = &mode {
        if target == id {
            return Err(AppError::invalid("target project must differ"));
        }
        get(db, target).await?;
    }
    let ts = now();
    let mut tx = db.begin().await?;
    match mode {
        DeleteMode::Trash => {
            sqlx::query("UPDATE notes SET deleted_at = ?, updated_at = ? WHERE project_id = ? AND deleted_at IS NULL")
                .bind(&ts).bind(&ts).bind(id).execute(&mut *tx).await?;
            sqlx::query("UPDATE tasks SET deleted_at = ?, updated_at = ? WHERE project_id = ? AND deleted_at IS NULL")
                .bind(&ts).bind(&ts).bind(id).execute(&mut *tx).await?;
            sqlx::query("UPDATE projects SET deleted_at = ?, is_favorite = 0, updated_at = ? WHERE id = ?")
                .bind(&ts).bind(&ts).bind(id).execute(&mut *tx).await?;
        }
        DeleteMode::MoveTo { project_id: target } => {
            sqlx::query("UPDATE notes SET project_id = ?, updated_at = ? WHERE project_id = ?")
                .bind(&target).bind(&ts).bind(id).execute(&mut *tx).await?;
            sqlx::query(
                "UPDATE tasks SET project_id = ?1, updated_at = ?3, column_id = (SELECT c.id FROM kanban_columns c
                   WHERE c.project_id = ?1 AND c.status_key = tasks.status ORDER BY c.position LIMIT 1)
                 WHERE project_id = ?2",
            )
            .bind(&target).bind(id).bind(&ts).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM projects WHERE id = ?").bind(id).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
