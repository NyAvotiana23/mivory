//! Evenement `data://changed` : le frontend invalide les requetes TanStack de l'entite
//! (`src/lib/queryClient.ts`, `ENTITIES`). Liste fermee : une faute de frappe ne compile pas.
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Entity {
    Notes,
    Tasks,
    Projects,
    Settings,
    Kanban,
}

impl Entity {
    pub const ALL: [Entity; 5] = [Entity::Notes, Entity::Tasks, Entity::Projects, Entity::Settings, Entity::Kanban];

    pub fn as_str(self) -> &'static str {
        match self {
            Entity::Notes => "notes",
            Entity::Tasks => "tasks",
            Entity::Projects => "projects",
            Entity::Settings => "settings",
            Entity::Kanban => "kanban",
        }
    }
}

/// A appeler apres chaque mutation (commandes IPC, MCP, worker, enregistreur).
pub fn emit_changed(app: &AppHandle, entity: Entity) {
    let _ = app.emit("data://changed", json!({ "entity": entity.as_str() }));
}

#[cfg(test)]
mod tests {
    use super::Entity;

    /// Contrat avec le frontend : meme liste, meme ordre que `ENTITIES` dans queryClient.ts.
    #[test]
    fn entities_match_frontend() {
        let ts = include_str!("../../src/lib/queryClient.ts");
        let line = ts.lines().find(|l| l.contains("export const ENTITIES")).expect("ENTITIES absent de queryClient.ts");
        let rust: Vec<String> = Entity::ALL.iter().map(|e| format!("\"{}\"", e.as_str())).collect();
        assert!(line.contains(&format!("[{}]", rust.join(", "))), "Entity (Rust) et ENTITIES (TS) divergent : {line}");
    }
}
