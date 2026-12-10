pub mod commands;

use super::notes::{self, NoteSummary};
use super::projects::STATUS_KEYS;
use crate::db::{new_id, now};
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Deserializer, Serialize};
use sqlx::types::Json;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub source_note_id: Option<String>,
    pub title: String,
    pub description: String,
    pub status: String,
    pub column_id: Option<String>,
    pub priority: i64,
    pub due_date: Option<String>,
    /// HH:MM (heure locale) ; seulement avec `due_date`.
    pub due_time: Option<String>,
    pub planned_date: Option<String>,
    pub estimate_min: Option<i64>,
    pub origin: String,
    pub user_edited: bool,
    pub position: f64,
    pub tags: Json<Vec<String>>,
    pub reasoning: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub deleted_at: Option<String>,
    pub subtask_total: i64,
    pub subtask_done: i64,
    pub source_note_title: Option<String>,
    pub project_name: String,
    pub project_color: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Subtask {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub done: bool,
    pub position: f64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct LinkedNote {
    pub id: String,
    pub title: String,
    pub relation: String,
    pub captured_at: String,
}

#[derive(Debug, Serialize)]
pub struct TaskDetail {
    pub task: Task,
    pub subtasks: Vec<Subtask>,
    pub notes: Vec<LinkedNote>,
}

const SELECT: &str = "SELECT t.id, t.project_id, t.source_note_id, t.title, t.description, t.status, t.column_id, t.priority,
    t.due_date, t.due_time, t.planned_date, t.estimate_min, t.origin, t.user_edited, t.position, t.tags, t.reasoning,
    t.created_at, t.updated_at, t.completed_at, t.deleted_at,
    (SELECT count(*) FROM subtasks s WHERE s.task_id = t.id) AS subtask_total,
    (SELECT count(*) FROM subtasks s WHERE s.task_id = t.id AND s.done = 1) AS subtask_done,
    (SELECT title FROM notes n WHERE n.id = t.source_note_id) AS source_note_title,
    p.name AS project_name, p.color AS project_color
    FROM tasks t JOIN projects p ON p.id = t.project_id";

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct TaskFilters {
    pub project_id: Option<String>,
    pub status: Option<Vec<String>>,
    pub priority: Option<i64>,
    pub tag: Option<String>,
    pub origin: Option<String>,
    pub due_from: Option<String>,
    pub due_to: Option<String>,
    pub planned_from: Option<String>,
    pub planned_to: Option<String>,
    /// Jour local de fin (YYYY-MM-DD, inclus) des taches terminees.
    pub completed_from: Option<String>,
    pub completed_to: Option<String>,
    /// Texte contenu dans le titre (sans casse pour l'ASCII).
    pub query: Option<String>,
    /// Sans filtre `status`, exclut terminees/annulees sauf si true.
    pub include_done: Option<bool>,
    /// Taches liees a cette note (source ou reference).
    pub note_id: Option<String>,
    /// priority (defaut) | position | due
    pub sort: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct NewTask {
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i64>,
    pub due_date: Option<String>,
    /// HH:MM (heure locale) ; ignoree sans `due_date`.
    pub due_time: Option<String>,
    pub planned_date: Option<String>,
    pub estimate_min: Option<i64>,
    pub tags: Option<Vec<String>>,
    pub source_note_id: Option<String>,
    /// ai | manual (les commandes IPC forcent `manual`)
    pub origin: Option<String>,
    pub reasoning: Option<String>,
}

fn double_option<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// Champ absent = inchange ; `null` = effacer.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub description: Option<String>,
    pub project_id: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i64>,
    #[serde(default, deserialize_with = "double_option")]
    pub due_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub due_time: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub planned_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub estimate_min: Option<Option<i64>>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MoveArgs {
    pub column_id: Option<String>,
    pub status: Option<String>,
    pub position: Option<f64>,
}

fn check_date(d: &Option<String>) -> AppResult<()> {
    if let Some(s) = d {
        chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| AppError::invalid(format!("bad date {s}")))?;
    }
    Ok(())
}

fn check_time(t: &Option<String>) -> AppResult<()> {
    if let Some(s) = t {
        // Format strict HH:MM : les rappels comparent des chaines (`due_date || 'T' || due_time`).
        let ok = s.len() == 5 && chrono::NaiveTime::parse_from_str(s, "%H:%M").is_ok();
        if !ok {
            return Err(AppError::invalid(format!("bad time {s}")));
        }
    }
    Ok(())
}

fn check_status(s: &str) -> AppResult<()> {
    if STATUS_KEYS.contains(&s) { Ok(()) } else { Err(AppError::invalid(format!("bad status {s}"))) }
}

fn check_priority(p: i64) -> AppResult<()> {
    if (1..=4).contains(&p) { Ok(()) } else { Err(AppError::invalid("priority must be 1..4")) }
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Premiere colonne du projet liee a ce statut.
pub async fn column_for_status(db: &SqlitePool, project_id: &str, status: &str) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT id FROM kanban_columns WHERE project_id = ? AND status_key = ? ORDER BY position LIMIT 1")
        .bind(project_id).bind(status).fetch_optional(db).await?)
}

async fn next_position(db: &SqlitePool, project_id: &str, status: &str) -> AppResult<f64> {
    let max: Option<f64> = sqlx::query_scalar("SELECT max(position) FROM tasks WHERE project_id = ? AND status = ? AND deleted_at IS NULL")
        .bind(project_id).bind(status).fetch_one(db).await?;
    Ok(max.unwrap_or(0.0) + 1024.0)
}

pub async fn list(db: &SqlitePool, f: &TaskFilters) -> AppResult<Vec<Task>> {
    let mut q = QueryBuilder::<Sqlite>::new(format!("{SELECT} WHERE t.deleted_at IS NULL AND p.deleted_at IS NULL"));
    if let Some(v) = &f.project_id { q.push(" AND t.project_id = ").push_bind(v); }
    match &f.status {
        Some(list) if !list.is_empty() => {
            q.push(" AND t.status IN (");
            let mut sep = q.separated(", ");
            for s in list { sep.push_bind(s); }
            q.push(")");
        }
        _ if f.include_done != Some(true) => { q.push(" AND t.status NOT IN ('done','cancelled')"); }
        _ => {}
    }
    if let Some(v) = f.priority { q.push(" AND t.priority = ").push_bind(v); }
    if let Some(v) = &f.origin { q.push(" AND t.origin = ").push_bind(v); }
    if let Some(v) = &f.tag { q.push(" AND EXISTS (SELECT 1 FROM json_each(t.tags) j WHERE j.value = ").push_bind(v).push(")"); }
    if let Some(v) = &f.due_from { q.push(" AND t.due_date >= ").push_bind(v); }
    if let Some(v) = &f.due_to { q.push(" AND t.due_date <= ").push_bind(v); }
    if let Some(v) = &f.planned_from { q.push(" AND t.planned_date >= ").push_bind(v); }
    if let Some(v) = &f.planned_to { q.push(" AND t.planned_date <= ").push_bind(v); }
    // completed_at est en UTC : comparaison sur le jour local.
    if let Some(v) = &f.completed_from { q.push(" AND date(t.completed_at, 'localtime') >= ").push_bind(v); }
    if let Some(v) = &f.completed_to { q.push(" AND date(t.completed_at, 'localtime') <= ").push_bind(v); }
    if let Some(v) = f.query.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        // `!` echappe les jokers de LIKE : le texte cherche est litteral.
        let like = format!("%{}%", v.replace('!', "!!").replace('%', "!%").replace('_', "!_"));
        q.push(" AND t.title LIKE ").push_bind(like).push(" ESCAPE '!'");
    }
    if let Some(v) = &f.note_id {
        q.push(" AND (t.source_note_id = ").push_bind(v)
            .push(" OR t.id IN (SELECT task_id FROM task_notes WHERE note_id = ").push_bind(v).push("))");
    }
    q.push(match f.sort.as_deref() {
        Some("position") => " ORDER BY t.position",
        Some("due") => " ORDER BY t.due_date IS NULL, t.due_date, t.priority",
        _ => " ORDER BY t.priority, t.due_date IS NULL, t.due_date, t.position",
    });
    q.push(" LIMIT ").push_bind(f.limit.unwrap_or(2000).clamp(1, 5000));
    Ok(q.build_query_as().fetch_all(db).await?)
}

pub async fn list_for_note(db: &SqlitePool, note_id: &str) -> AppResult<Vec<Task>> {
    list(db, &TaskFilters { note_id: Some(note_id.into()), include_done: Some(true), sort: Some("position".into()), ..Default::default() }).await
}

pub async fn get_task(db: &SqlitePool, id: &str) -> AppResult<Task> {
    sqlx::query_as(&format!("{SELECT} WHERE t.id = ?"))
        .bind(id).fetch_optional(db).await?
        .ok_or_else(|| AppError::not_found(format!("task {id}")))
}

pub async fn get(db: &SqlitePool, id: &str) -> AppResult<TaskDetail> {
    let task = get_task(db, id).await?;
    let subtasks = sqlx::query_as("SELECT * FROM subtasks WHERE task_id = ? ORDER BY position").bind(id).fetch_all(db).await?;
    let notes = sqlx::query_as(
        "SELECT n.id, n.title, x.relation, n.captured_at FROM (
            SELECT note_id, relation FROM task_notes WHERE task_id = ?1
            UNION SELECT source_note_id, 'source' FROM tasks WHERE id = ?1 AND source_note_id IS NOT NULL) x
         JOIN notes n ON n.id = x.note_id ORDER BY n.captured_at",
    )
    .bind(id).fetch_all(db).await?;
    Ok(TaskDetail { task, subtasks, notes })
}

pub async fn create(db: &SqlitePool, t: NewTask) -> AppResult<Task> {
    let title = t.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::invalid("task title required"));
    }
    let status = t.status.unwrap_or_else(|| "todo".into());
    check_status(&status)?;
    let priority = t.priority.unwrap_or(3);
    check_priority(priority)?;
    check_date(&t.due_date)?;
    check_date(&t.planned_date)?;
    let due_time = t.due_time.filter(|_| t.due_date.is_some());
    check_time(&due_time)?;
    let origin = t.origin.unwrap_or_else(|| "manual".into());
    if origin != "ai" && origin != "manual" {
        return Err(AppError::invalid("bad origin"));
    }
    super::projects::get(db, &t.project_id).await?;
    let (id, ts) = (new_id(), now());
    let col = column_for_status(db, &t.project_id, &status).await?;
    let pos = next_position(db, &t.project_id, &status).await?;
    sqlx::query(
        "INSERT INTO tasks (id, project_id, source_note_id, title, description, status, column_id, priority, due_date,
            due_time, planned_date, estimate_min, origin, position, tags, reasoning, created_at, updated_at, completed_at)
         VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&id).bind(&t.project_id).bind(&t.source_note_id).bind(title).bind(t.description.unwrap_or_default())
    .bind(&status).bind(col).bind(priority).bind(&t.due_date).bind(due_time).bind(&t.planned_date).bind(t.estimate_min)
    .bind(origin).bind(pos).bind(Json(t.tags.unwrap_or_default())).bind(&t.reasoning).bind(&ts).bind(&ts)
    .bind((status == "done").then(|| ts.clone()))
    .execute(db).await?;
    if let Some(n) = &t.source_note_id {
        link_note(db, &id, n, "source").await?;
    }
    get_task(db, &id).await
}

pub async fn update(db: &SqlitePool, id: &str, p: TaskPatch) -> AppResult<Task> {
    let cur = get_task(db, id).await?;
    let title = match &p.title {
        Some(t) if t.trim().is_empty() => return Err(AppError::invalid("task title required")),
        Some(t) => t.trim().to_string(),
        None => cur.title.clone(),
    };
    let status = p.status.clone().unwrap_or_else(|| cur.status.clone());
    check_status(&status)?;
    let priority = p.priority.unwrap_or(cur.priority);
    check_priority(priority)?;
    let due = p.due_date.clone().unwrap_or_else(|| cur.due_date.clone());
    let planned = p.planned_date.clone().unwrap_or_else(|| cur.planned_date.clone());
    check_date(&due)?;
    check_date(&planned)?;
    // Sans date d'echeance, l'heure n'a pas de sens : elle est effacee.
    let due_time = if due.is_none() { None } else { p.due_time.clone().unwrap_or_else(|| cur.due_time.clone()) };
    check_time(&due_time)?;
    let description = p.description.clone().unwrap_or_else(|| cur.description.clone());
    let project_id = p.project_id.clone().unwrap_or_else(|| cur.project_id.clone());
    if project_id != cur.project_id {
        super::projects::get(db, &project_id).await?;
    }
    // L-04 : une tache IA modifiee par l'utilisateur n'est plus remplacee par une re-analyse.
    let edited = cur.user_edited
        || (cur.origin == "ai"
            && (title != cur.title || description != cur.description || status != cur.status || priority != cur.priority
                || due != cur.due_date || due_time != cur.due_time || planned != cur.planned_date || project_id != cur.project_id));
    let moved = status != cur.status || project_id != cur.project_id;
    let column = if moved { column_for_status(db, &project_id, &status).await? } else { cur.column_id.clone() };
    let position = if moved { next_position(db, &project_id, &status).await? } else { cur.position };
    let completed = if status == "done" { cur.completed_at.clone().or_else(|| Some(now())) } else { None };
    sqlx::query(
        "UPDATE tasks SET title=?, description=?, project_id=?, status=?, column_id=?, priority=?, due_date=?, due_time=?, planned_date=?,
            estimate_min=?, tags=?, user_edited=?, position=?, completed_at=?, updated_at=? WHERE id=?",
    )
    .bind(title).bind(description).bind(project_id).bind(status).bind(column).bind(priority).bind(due).bind(due_time).bind(planned)
    .bind(p.estimate_min.unwrap_or(cur.estimate_min)).bind(p.tags.map(Json).unwrap_or(cur.tags))
    .bind(edited).bind(position).bind(completed).bind(now()).bind(id)
    .execute(db).await?;
    get_task(db, id).await
}

/// Deplacement kanban : une colonne cible fixe le statut (F-KAN-03).
pub async fn move_task(db: &SqlitePool, id: &str, m: MoveArgs) -> AppResult<Task> {
    let cur = get_task(db, id).await?;
    let (column_id, status) = if let Some(cid) = &m.column_id {
        let (pid, key): (String, String) = sqlx::query_as("SELECT project_id, status_key FROM kanban_columns WHERE id = ?")
            .bind(cid).fetch_optional(db).await?
            .ok_or_else(|| AppError::not_found(format!("column {cid}")))?;
        if pid != cur.project_id {
            return Err(AppError::invalid("column belongs to another project"));
        }
        (Some(cid.clone()), key)
    } else if let Some(s) = &m.status {
        check_status(s)?;
        (column_for_status(db, &cur.project_id, s).await?, s.clone())
    } else {
        (cur.column_id.clone(), cur.status.clone())
    };
    let position = match m.position {
        Some(p) => p,
        None if status != cur.status || column_id != cur.column_id => next_position(db, &cur.project_id, &status).await?,
        None => cur.position,
    };
    let edited = cur.user_edited || (cur.origin == "ai" && (status != cur.status || column_id != cur.column_id));
    let completed = if status == "done" { cur.completed_at.clone().or_else(|| Some(now())) } else { None };
    sqlx::query("UPDATE tasks SET status=?, column_id=?, position=?, user_edited=?, completed_at=?, updated_at=? WHERE id=?")
        .bind(status).bind(column_id).bind(position).bind(edited).bind(completed).bind(now()).bind(id)
        .execute(db).await?;
    get_task(db, id).await
}

/// Suppression douce.
pub async fn delete(db: &SqlitePool, id: &str) -> AppResult<()> {
    get_task(db, id).await?;
    sqlx::query("UPDATE tasks SET deleted_at = ?, updated_at = ? WHERE id = ?").bind(now()).bind(now()).bind(id).execute(db).await?;
    Ok(())
}

pub async fn restore(db: &SqlitePool, id: &str) -> AppResult<Task> {
    get_task(db, id).await?;
    sqlx::query("UPDATE tasks SET deleted_at = NULL, updated_at = ? WHERE id = ?").bind(now()).bind(id).execute(db).await?;
    get_task(db, id).await
}

/// F-NOTIF-01 : marque les taches ouvertes dont l'echeance (date + heure locales) tombe dans les
/// `lead_min` prochaines minutes et qui n'ont pas encore ete rappelees pour cette echeance. Retourne leur nombre.
pub async fn take_due_reminders(db: &SqlitePool, now: chrono::NaiveDateTime, lead_min: i64) -> AppResult<u64> {
    const FMT: &str = "%Y-%m-%dT%H:%M";
    let until = now + chrono::Duration::minutes(lead_min);
    let sql = format!(
        "UPDATE tasks SET due_reminded_for = due_date || 'T' || due_time WHERE id IN (
            SELECT t.id FROM tasks t JOIN projects p ON p.id = t.project_id
            WHERE {OPEN} AND t.due_time IS NOT NULL
              AND t.due_date || 'T' || t.due_time > ?1 AND t.due_date || 'T' || t.due_time <= ?2
              AND t.due_reminded_for IS NOT t.due_date || 'T' || t.due_time)"
    );
    let done = sqlx::query(&sql).bind(now.format(FMT).to_string()).bind(until.format(FMT).to_string()).execute(db).await?;
    Ok(done.rows_affected())
}

// ---- sous-taches ----

pub async fn subtask_create(db: &SqlitePool, task_id: &str, title: &str) -> AppResult<Subtask> {
    if title.trim().is_empty() {
        return Err(AppError::invalid("subtask title required"));
    }
    get_task(db, task_id).await?;
    let id = new_id();
    let max: Option<f64> = sqlx::query_scalar("SELECT max(position) FROM subtasks WHERE task_id = ?").bind(task_id).fetch_one(db).await?;
    sqlx::query("INSERT INTO subtasks (id, task_id, title, position) VALUES (?,?,?,?)")
        .bind(&id).bind(task_id).bind(title.trim()).bind(max.unwrap_or(0.0) + 1024.0).execute(db).await?;
    Ok(sqlx::query_as("SELECT * FROM subtasks WHERE id = ?").bind(id).fetch_one(db).await?)
}

pub async fn subtask_update(db: &SqlitePool, id: &str, title: Option<&str>, done: Option<bool>) -> AppResult<Subtask> {
    let cur: Subtask = sqlx::query_as("SELECT * FROM subtasks WHERE id = ?").bind(id).fetch_optional(db).await?
        .ok_or_else(|| AppError::not_found(format!("subtask {id}")))?;
    let title = title.map(str::trim).filter(|t| !t.is_empty()).map(String::from).unwrap_or(cur.title);
    sqlx::query("UPDATE subtasks SET title = ?, done = ? WHERE id = ?").bind(title).bind(done.unwrap_or(cur.done)).bind(id).execute(db).await?;
    Ok(sqlx::query_as("SELECT * FROM subtasks WHERE id = ?").bind(id).fetch_one(db).await?)
}

pub async fn subtask_delete(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM subtasks WHERE id = ?").bind(id).execute(db).await?;
    Ok(())
}

// ---- liens note <-> tache ----

pub async fn link_note(db: &SqlitePool, task_id: &str, note_id: &str, relation: &str) -> AppResult<()> {
    sqlx::query("INSERT OR IGNORE INTO task_notes (task_id, note_id, relation, created_at) VALUES (?,?,?,?)")
        .bind(task_id).bind(note_id).bind(relation).bind(now()).execute(db).await?;
    Ok(())
}

pub async fn unlink_note(db: &SqlitePool, task_id: &str, note_id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM task_notes WHERE task_id = ? AND note_id = ?").bind(task_id).bind(note_id).execute(db).await?;
    Ok(())
}

// ---- vues ----

#[derive(Debug, Serialize)]
pub struct MyDay {
    pub date: String,
    pub today: Vec<Task>,
    pub overdue: Vec<Task>,
}

const OPEN: &str = "t.deleted_at IS NULL AND p.deleted_at IS NULL AND p.is_archived = 0 AND t.status NOT IN ('done','cancelled','proposed')";

/// F-DASH-03 : echeance ou date planifiee = `date`, plus les retards, tries par priorite.
pub async fn my_day(db: &SqlitePool, date: &str, project_id: Option<&str>) -> AppResult<MyDay> {
    check_date(&Some(date.to_string()))?;
    let proj = if project_id.is_some() { " AND t.project_id = ?2" } else { "" };
    let order = " ORDER BY t.priority, t.due_date IS NULL, t.due_date, t.position";
    let run = |cond: &'static str| {
        let sql = format!("{SELECT} WHERE {OPEN} AND {cond}{proj}{order}");
        async move {
            let mut q = sqlx::query_as::<_, Task>(&sql).bind(date);
            if let Some(p) = project_id { q = q.bind(p); }
            q.fetch_all(db).await
        }
    };
    let today = run("(t.due_date = ?1 OR t.planned_date = ?1)").await?;
    let overdue = run("(t.due_date < ?1 OR (t.due_date IS NULL AND t.planned_date < ?1)) AND NOT (t.due_date IS ?1 OR t.planned_date IS ?1)").await?;
    Ok(MyDay { date: date.to_string(), today, overdue })
}

pub async fn recent_ai(db: &SqlitePool, days: i64, project_id: Option<&str>) -> AppResult<Vec<Task>> {
    let cutoff = (chrono::Utc::now() - chrono::Duration::days(days.max(0))).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let mut q = QueryBuilder::<Sqlite>::new(format!(
        "{SELECT} WHERE t.deleted_at IS NULL AND p.deleted_at IS NULL AND t.origin = 'ai' AND t.created_at >= "
    ));
    q.push_bind(cutoff);
    if let Some(p) = project_id { q.push(" AND t.project_id = ").push_bind(p); }
    q.push(" ORDER BY t.created_at DESC LIMIT 50");
    Ok(q.build_query_as().fetch_all(db).await?)
}

#[derive(Debug, Serialize)]
pub struct Progress {
    pub done: i64,
    pub total: i64,
    pub percent: i64,
}

#[derive(Debug, Serialize)]
pub struct Dashboard {
    pub date: String,
    pub today: Vec<Task>,
    pub overdue: Vec<Task>,
    pub recent_ai: Vec<Task>,
    pub recent_notes: Vec<NoteSummary>,
    pub error_notes: Vec<NoteSummary>,
    pub progress: Progress,
}

pub async fn dashboard(db: &SqlitePool, project_id: Option<&str>, date: Option<&str>) -> AppResult<Dashboard> {
    let date = date.map(String::from).unwrap_or_else(today);
    let day = my_day(db, &date, project_id).await?;
    let recent_ai = recent_ai(db, 7, project_id).await?;
    let nf = |status: Option<&str>| notes::NoteFilters {
        project_id: project_id.map(String::from),
        status: status.map(String::from),
        limit: Some(10),
        ..Default::default()
    };
    let recent_notes = notes::list(db, &nf(None)).await?;
    let mut error_notes = notes::list(db, &nf(Some("error_llm"))).await?;
    error_notes.extend(notes::list(db, &nf(Some("error_stt"))).await?);
    let (done, total): (i64, i64) = sqlx::query_as(
        "SELECT coalesce(sum(t.status = 'done'), 0), count(*) FROM tasks t JOIN projects p ON p.id = t.project_id
         WHERE t.deleted_at IS NULL AND p.deleted_at IS NULL AND t.status NOT IN ('cancelled','proposed') AND (?1 IS NULL OR t.project_id = ?1)",
    )
    .bind(project_id).fetch_one(db).await?;
    let percent = if total == 0 { 0 } else { done * 100 / total };
    Ok(Dashboard { date, today: day.today, overdue: day.overdue, recent_ai, recent_notes, error_notes, progress: Progress { done, total, percent } })
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct WeekCount {
    /// Lundi de la semaine (YYYY-MM-DD)
    pub week: String,
    pub count: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ProjectNoteCount {
    pub project_id: String,
    pub name: String,
    pub color: String,
    pub count: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct LangMinutes {
    pub language: String,
    pub minutes: f64,
}

#[derive(Debug, Serialize)]
pub struct Stats {
    pub done_per_week: Vec<WeekCount>,
    pub notes_per_project: Vec<ProjectNoteCount>,
    pub audio_minutes_per_language: Vec<LangMinutes>,
}

/// F-DASH-05
pub async fn stats(db: &SqlitePool, project_id: Option<&str>) -> AppResult<Stats> {
    let done_per_week = sqlx::query_as(
        "SELECT date(completed_at, 'weekday 0', '-6 days') AS week, count(*) AS count FROM tasks
         WHERE deleted_at IS NULL AND status = 'done' AND completed_at >= date('now', '-56 days')
           AND (?1 IS NULL OR project_id = ?1) GROUP BY week ORDER BY week",
    )
    .bind(project_id).fetch_all(db).await?;
    let notes_per_project = sqlx::query_as(
        "SELECT p.id AS project_id, p.name, p.color, count(n.id) AS count FROM projects p
         LEFT JOIN notes n ON n.project_id = p.id AND n.deleted_at IS NULL
         WHERE p.deleted_at IS NULL AND (?1 IS NULL OR p.id = ?1) GROUP BY p.id ORDER BY count DESC, p.name",
    )
    .bind(project_id).fetch_all(db).await?;
    let audio_minutes_per_language = sqlx::query_as(
        "SELECT coalesce(n.language, 'unknown') AS language, round(sum(af.duration_ms) / 60000.0, 1) AS minutes
         FROM audio_files af JOIN notes n ON n.id = af.note_id
         WHERE n.deleted_at IS NULL AND (?1 IS NULL OR n.project_id = ?1) GROUP BY language ORDER BY minutes DESC",
    )
    .bind(project_id).fetch_all(db).await?;
    Ok(Stats { done_per_week, notes_per_project, audio_minutes_per_language })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;
    use crate::projects;

    fn new(pid: &str, title: &str) -> NewTask {
        NewTask { project_id: pid.into(), title: title.into(), description: None, status: None, priority: None,
            due_date: None, due_time: None, planned_date: None, estimate_min: None, tags: None, source_note_id: None, origin: None, reasoning: None }
    }

    #[tokio::test]
    async fn due_time_reminder_fires_once_and_filters_work() {
        let db = connect_memory().await.unwrap();
        let def = projects::get_default(&db).await.unwrap();
        let at = |h, m| chrono::NaiveDate::from_ymd_opt(2026, 10, 21).unwrap().and_hms_opt(h, m, 0).unwrap();
        let t = create(&db, NewTask { due_date: Some("2026-10-21".into()), due_time: Some("14:30".into()), ..new(&def.id, "Appel 100%") }).await.unwrap();
        assert_eq!(t.due_time.as_deref(), Some("14:30"));
        assert!(create(&db, NewTask { due_date: Some("2026-10-21".into()), due_time: Some("25:00".into()), ..new(&def.id, "x") }).await.is_err());
        // heure ignoree sans date
        let no_date = create(&db, NewTask { due_time: Some("09:00".into()), ..new(&def.id, "sans date") }).await.unwrap();
        assert!(no_date.due_time.is_none());

        assert_eq!(take_due_reminders(&db, at(13, 0), 60).await.unwrap(), 0, "plus d'une heure avant");
        assert_eq!(take_due_reminders(&db, at(13, 45), 60).await.unwrap(), 1);
        assert_eq!(take_due_reminders(&db, at(13, 50), 60).await.unwrap(), 0, "un seul rappel par echeance");
        // echeance deplacee : nouveau rappel ; date effacee : heure effacee
        update(&db, &t.id, TaskPatch { due_time: Some(Some("14:45".into())), ..Default::default() }).await.unwrap();
        assert_eq!(take_due_reminders(&db, at(13, 50), 60).await.unwrap(), 1);
        let cleared = update(&db, &t.id, TaskPatch { due_date: Some(None), ..Default::default() }).await.unwrap();
        assert!(cleared.due_time.is_none());

        // recherche par titre : `%` est litteral
        let by = |q: &str| TaskFilters { query: Some(q.into()), ..Default::default() };
        assert_eq!(list(&db, &by("appel 100%")).await.unwrap().len(), 1);
        assert_eq!(list(&db, &by("%")).await.unwrap().len(), 1);
        // filtre sur le jour de fin
        update(&db, &t.id, TaskPatch { status: Some("done".into()), ..Default::default() }).await.unwrap();
        let done = |from: &str| TaskFilters { status: Some(vec!["done".into()]), completed_from: Some(from.into()), ..Default::default() };
        assert_eq!(list(&db, &done("2000-01-01")).await.unwrap().len(), 1);
        assert_eq!(list(&db, &done("2999-01-01")).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn ai_task_edit_marks_user_edited_and_move_sets_status() {
        let db = connect_memory().await.unwrap();
        let def = projects::get_default(&db).await.unwrap();
        let t = create(&db, NewTask { origin: Some("ai".into()), due_date: Some("2026-10-20".into()), ..new(&def.id, "Faire X") }).await.unwrap();
        assert!(!t.user_edited && t.column_id.is_some());
        let t = update(&db, &t.id, TaskPatch { estimate_min: Some(Some(30)), ..Default::default() }).await.unwrap();
        assert!(!t.user_edited, "estimate is not a significant edit");
        // deplacement vers la colonne "done"
        let col: String = sqlx::query_scalar("SELECT id FROM kanban_columns WHERE project_id = ? AND status_key = 'done'")
            .bind(&def.id).fetch_one(&db).await.unwrap();
        let t = move_task(&db, &t.id, MoveArgs { column_id: Some(col.clone()), status: None, position: None }).await.unwrap();
        assert_eq!((t.status.as_str(), t.user_edited, t.completed_at.is_some()), ("done", true, true));
        let t = update(&db, &t.id, TaskPatch { due_date: Some(None), ..Default::default() }).await.unwrap();
        assert!(t.due_date.is_none());
        assert!(update(&db, &t.id, TaskPatch { priority: Some(9), ..Default::default() }).await.is_err());
    }

    #[tokio::test]
    async fn my_day_and_dashboard() {
        let db = connect_memory().await.unwrap();
        let def = projects::get_default(&db).await.unwrap();
        create(&db, NewTask { due_date: Some("2026-10-21".into()), priority: Some(1), ..new(&def.id, "today") }).await.unwrap();
        create(&db, NewTask { due_date: Some("2026-10-10".into()), ..new(&def.id, "late") }).await.unwrap();
        create(&db, NewTask { planned_date: Some("2026-10-21".into()), ..new(&def.id, "planned") }).await.unwrap();
        create(&db, new(&def.id, "nodate")).await.unwrap();
        let d = my_day(&db, "2026-10-21", None).await.unwrap();
        assert_eq!((d.today.len(), d.overdue.len()), (2, 1));
        assert_eq!(d.today[0].title, "today");
        let dash = dashboard(&db, None, Some("2026-10-21")).await.unwrap();
        assert_eq!(dash.progress.total, 4);
        assert!(stats(&db, None).await.is_ok());
    }
}
