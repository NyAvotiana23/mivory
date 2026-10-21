use super::projects::STATUS_KEYS;
use crate::db::new_id;
use crate::error::{AppError, AppResult};
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct KanbanColumn {
    pub id: String,
    pub project_id: String,
    /// NULL = libelle traduit a partir de `status_key` par l'UI.
    pub name: Option<String>,
    pub status_key: String,
    pub position: i64,
    pub hidden: bool,
    pub wip_limit: Option<i64>,
}

pub async fn list_columns(db: &SqlitePool, project_id: &str) -> AppResult<Vec<KanbanColumn>> {
    Ok(sqlx::query_as("SELECT * FROM kanban_columns WHERE project_id = ? ORDER BY position").bind(project_id).fetch_all(db).await?)
}

async fn get(db: &SqlitePool, id: &str) -> AppResult<KanbanColumn> {
    sqlx::query_as("SELECT * FROM kanban_columns WHERE id = ?").bind(id).fetch_optional(db).await?
        .ok_or_else(|| AppError::not_found(format!("column {id}")))
}

pub async fn create_column(db: &SqlitePool, project_id: &str, name: &str, status_key: &str) -> AppResult<KanbanColumn> {
    if !STATUS_KEYS.contains(&status_key) {
        return Err(AppError::invalid(format!("bad status {status_key}")));
    }
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::invalid("column name required"));
    }
    super::projects::get(db, project_id).await?;
    let id = new_id();
    let max: Option<i64> = sqlx::query_scalar("SELECT max(position) FROM kanban_columns WHERE project_id = ?").bind(project_id).fetch_one(db).await?;
    sqlx::query("INSERT INTO kanban_columns (id, project_id, name, status_key, position) VALUES (?,?,?,?,?)")
        .bind(&id).bind(project_id).bind(name).bind(status_key).bind(max.unwrap_or(-1) + 1).execute(db).await?;
    get(db, &id).await
}

/// `None`/vide remet le libelle par defaut (traduit).
pub async fn rename_column(db: &SqlitePool, id: &str, name: Option<&str>) -> AppResult<KanbanColumn> {
    get(db, id).await?;
    let name = name.map(str::trim).filter(|n| !n.is_empty());
    sqlx::query("UPDATE kanban_columns SET name = ? WHERE id = ?").bind(name).bind(id).execute(db).await?;
    get(db, id).await
}

pub async fn reorder_columns(db: &SqlitePool, project_id: &str, ordered_ids: &[String]) -> AppResult<Vec<KanbanColumn>> {
    let mut tx = db.begin().await?;
    for (i, id) in ordered_ids.iter().enumerate() {
        sqlx::query("UPDATE kanban_columns SET position = ? WHERE id = ? AND project_id = ?")
            .bind(i as i64).bind(id).bind(project_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    list_columns(db, project_id).await
}

pub async fn set_hidden(db: &SqlitePool, id: &str, hidden: bool) -> AppResult<KanbanColumn> {
    get(db, id).await?;
    sqlx::query("UPDATE kanban_columns SET hidden = ? WHERE id = ?").bind(hidden).bind(id).execute(db).await?;
    get(db, id).await
}

/// Supprime une colonne ; ses taches passent dans une autre colonne du meme statut.
/// Refuse de supprimer la derniere colonne d'un statut (chaque statut doit rester atteignable).
pub async fn delete_column(db: &SqlitePool, id: &str) -> AppResult<()> {
    let col = get(db, id).await?;
    let other: Option<String> = sqlx::query_scalar(
        "SELECT id FROM kanban_columns WHERE project_id = ? AND status_key = ? AND id <> ? ORDER BY position LIMIT 1",
    )
    .bind(&col.project_id).bind(&col.status_key).bind(id).fetch_optional(db).await?;
    let Some(other) = other else {
        return Err(AppError::invalid("cannot delete the last column of a status"));
    };
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE tasks SET column_id = ? WHERE column_id = ?").bind(other).bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM kanban_columns WHERE id = ?").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;
    use crate::services::projects;

    #[tokio::test]
    async fn columns_lifecycle() {
        let db = connect_memory().await.unwrap();
        let def = projects::get_default(&db).await.unwrap();
        let cols = list_columns(&db, &def.id).await.unwrap();
        assert_eq!(cols.len(), 6);
        // derniere colonne d'un statut : refus
        assert!(delete_column(&db, &cols[1].id).await.is_err());
        let extra = create_column(&db, &def.id, "Review", "in_progress").await.unwrap();
        delete_column(&db, &extra.id).await.unwrap();
        // un nouveau projet recoit ses 6 colonnes
        let p = projects::create(&db, projects::NewProject { name: "P2".into(), color: None, icon: None, description: None }).await.unwrap();
        assert_eq!(list_columns(&db, &p.id).await.unwrap().len(), 6);
    }

    #[tokio::test]
    async fn default_project_is_protected() {
        let db = connect_memory().await.unwrap();
        let def = projects::get_default(&db).await.unwrap();
        assert!(projects::set_archived(&db, &def.id, true).await.is_err());
        assert!(projects::delete(&db, &def.id, projects::DeleteMode::Trash).await.is_err());
        // garde-fou DB (triggers) meme en SQL brut
        assert!(sqlx::query("DELETE FROM projects WHERE id = ?").bind(&def.id).execute(&db).await.is_err());
        assert!(sqlx::query("UPDATE projects SET is_archived = 1 WHERE id = ?").bind(&def.id).execute(&db).await.is_err());
        // suppression d'un projet : mode move_to
        let p = projects::create(&db, projects::NewProject { name: "Tmp".into(), color: None, icon: None, description: None }).await.unwrap();
        crate::services::notes::create_text(&db, &p.id, "hello").await.unwrap();
        projects::delete(&db, &p.id, projects::DeleteMode::MoveTo { project_id: def.id.clone() }).await.unwrap();
        assert_eq!(projects::get(&db, &def.id).await.unwrap().note_count, 1);
    }

    #[tokio::test]
    async fn migrations_seed() {
        let db = connect_memory().await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_profiles").fetch_one(&db).await.unwrap();
        assert_eq!(n, 3);
        let fb: Option<String> = sqlx::query_scalar("SELECT fallback_profile_id FROM ai_profiles WHERE id = 'llm-default'").fetch_one(&db).await.unwrap();
        assert_eq!(fb.as_deref(), Some("llm-backup"));
    }
}
