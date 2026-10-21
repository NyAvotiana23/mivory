-- ai-note : schema complet (PRD 9.6 + tables techniques).
-- Conventions : ids = UUID texte ; horodatages = RFC3339 UTC texte ; dates = YYYY-MM-DD ; booleens = 0/1.

CREATE TABLE projects (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    color        TEXT NOT NULL DEFAULT '#6366f1',
    icon         TEXT NOT NULL DEFAULT 'folder',
    description  TEXT NOT NULL DEFAULT '',
    is_default   INTEGER NOT NULL DEFAULT 0,
    is_favorite  INTEGER NOT NULL DEFAULT 0,
    is_archived  INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    deleted_at   TEXT
);
CREATE UNIQUE INDEX idx_projects_default ON projects(is_default) WHERE is_default = 1;

-- L-05 / F-PROJ-02 : le projet par defaut ne peut etre ni supprime ni archive.
CREATE TRIGGER projects_default_no_delete BEFORE DELETE ON projects WHEN old.is_default = 1
BEGIN SELECT RAISE(ABORT, 'default project cannot be deleted'); END;
CREATE TRIGGER projects_default_no_archive BEFORE UPDATE ON projects
WHEN old.is_default = 1 AND (new.is_archived = 1 OR new.deleted_at IS NOT NULL OR new.is_default = 0)
BEGIN SELECT RAISE(ABORT, 'default project cannot be archived or deleted'); END;

CREATE TABLE notes (
    id                  TEXT PRIMARY KEY,
    project_id          TEXT NOT NULL REFERENCES projects(id),
    kind                TEXT NOT NULL CHECK (kind IN ('voice','text')),
    status              TEXT NOT NULL DEFAULT 'saved'
        CHECK (status IN ('recording','saved','transcribing','transcribed','analyzing','analyzed','error_stt','error_llm')),
    title               TEXT NOT NULL DEFAULT '',
    transcript          TEXT,
    content_md          TEXT NOT NULL DEFAULT '',
    language            TEXT,
    language_confirmed  INTEGER NOT NULL DEFAULT 0,
    transcript_verified INTEGER NOT NULL DEFAULT 0,
    captured_at         TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    archived_at         TEXT,
    deleted_at          TEXT,
    ai_error            TEXT
);
CREATE INDEX idx_notes_project ON notes(project_id, captured_at);
CREATE INDEX idx_notes_captured ON notes(captured_at);
CREATE INDEX idx_notes_status ON notes(status);

CREATE TABLE audio_files (
    note_id      TEXT PRIMARY KEY REFERENCES notes(id) ON DELETE CASCADE,
    path         TEXT NOT NULL,
    duration_ms  INTEGER NOT NULL DEFAULT 0,
    sample_rate  INTEGER NOT NULL DEFAULT 16000,
    codec        TEXT NOT NULL DEFAULT 'flac',
    sha256       TEXT,
    input_device TEXT,
    size_bytes   INTEGER NOT NULL DEFAULT 0,
    created_at   TEXT NOT NULL
);

CREATE TABLE note_analysis (
    note_id         TEXT PRIMARY KEY REFERENCES notes(id) ON DELETE CASCADE,
    summary         TEXT NOT NULL DEFAULT '',
    category        TEXT,
    topics          TEXT NOT NULL DEFAULT '[]',
    open_questions  TEXT NOT NULL DEFAULT '[]',
    raw_json        TEXT,
    profile_id      TEXT,
    model           TEXT,
    created_at      TEXT NOT NULL
);

CREATE TABLE note_versions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    note_id     TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    content_md  TEXT NOT NULL,
    created_at  TEXT NOT NULL
);
CREATE INDEX idx_note_versions_note ON note_versions(note_id, id);

CREATE TABLE kanban_columns (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    name        TEXT,
    status_key  TEXT NOT NULL CHECK (status_key IN ('proposed','todo','in_progress','blocked','done','cancelled')),
    position    INTEGER NOT NULL DEFAULT 0,
    hidden      INTEGER NOT NULL DEFAULT 0,
    wip_limit   INTEGER
);
CREATE INDEX idx_columns_project ON kanban_columns(project_id, position);

CREATE TABLE tasks (
    id             TEXT PRIMARY KEY,
    project_id     TEXT NOT NULL REFERENCES projects(id),
    source_note_id TEXT REFERENCES notes(id) ON DELETE SET NULL,
    title          TEXT NOT NULL,
    description    TEXT NOT NULL DEFAULT '',
    status         TEXT NOT NULL DEFAULT 'todo'
        CHECK (status IN ('proposed','todo','in_progress','blocked','done','cancelled')),
    column_id      TEXT REFERENCES kanban_columns(id) ON DELETE SET NULL,
    priority       INTEGER NOT NULL DEFAULT 3 CHECK (priority BETWEEN 1 AND 4),
    due_date       TEXT,
    planned_date   TEXT,
    estimate_min   INTEGER,
    origin         TEXT NOT NULL DEFAULT 'manual' CHECK (origin IN ('ai','manual')),
    user_edited    INTEGER NOT NULL DEFAULT 0,
    position       REAL NOT NULL DEFAULT 0,
    tags           TEXT NOT NULL DEFAULT '[]',
    reasoning      TEXT,
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL,
    completed_at   TEXT,
    deleted_at     TEXT
);
CREATE INDEX idx_tasks_project ON tasks(project_id, status);
CREATE INDEX idx_tasks_due ON tasks(due_date);
CREATE INDEX idx_tasks_planned ON tasks(planned_date);
CREATE INDEX idx_tasks_source ON tasks(source_note_id);

-- Lien note <-> tache (many-to-many) : sert aussi a la deduplication (F-TASK-08).
CREATE TABLE task_notes (
    task_id    TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    note_id    TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    relation   TEXT NOT NULL DEFAULT 'reference',
    created_at TEXT NOT NULL,
    PRIMARY KEY (task_id, note_id)
);
CREATE INDEX idx_task_notes_note ON task_notes(note_id);

CREATE TABLE subtasks (
    id        TEXT PRIMARY KEY,
    task_id   TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    title     TEXT NOT NULL,
    done      INTEGER NOT NULL DEFAULT 0,
    position  REAL NOT NULL DEFAULT 0
);
CREATE INDEX idx_subtasks_task ON subtasks(task_id);

CREATE TABLE jobs (
    id          TEXT PRIMARY KEY,
    kind        TEXT NOT NULL,
    note_id     TEXT REFERENCES notes(id) ON DELETE CASCADE,
    status      TEXT NOT NULL DEFAULT 'pending',
    attempts    INTEGER NOT NULL DEFAULT 0,
    next_run_at TEXT NOT NULL,
    last_error  TEXT,
    payload     TEXT NOT NULL DEFAULT '{}',
    created_at  TEXT NOT NULL,
    updated_at  TEXT
);
CREATE INDEX idx_jobs_due ON jobs(status, next_run_at);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE feature_flags (
    key        TEXT PRIMARY KEY,
    enabled    INTEGER NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE ai_profiles (
    id                   TEXT PRIMARY KEY,
    step                 TEXT NOT NULL CHECK (step IN ('stt','llm')),
    kind                 TEXT NOT NULL,
    base_url             TEXT,
    model                TEXT NOT NULL,
    secret_ref           TEXT,
    params               TEXT NOT NULL DEFAULT '{}',
    fallback_profile_id  TEXT REFERENCES ai_profiles(id) ON DELETE SET NULL
);

CREATE TABLE digest_log (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    sent_at    TEXT NOT NULL,
    status     TEXT NOT NULL,
    recipient  TEXT,
    subject    TEXT,
    error      TEXT,
    task_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE dictionary (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    term TEXT NOT NULL UNIQUE
);

-- Recherche plein texte (F-NOTE-06) ; maintenue par triggers.
CREATE VIRTUAL TABLE notes_fts USING fts5(
    note_id UNINDEXED, title, content_md, transcript, topics,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER notes_fts_ai AFTER INSERT ON notes BEGIN
    INSERT INTO notes_fts(note_id, title, content_md, transcript, topics)
    VALUES (new.id, new.title, new.content_md, coalesce(new.transcript, ''), '');
END;
CREATE TRIGGER notes_fts_au AFTER UPDATE OF title, content_md, transcript ON notes BEGIN
    DELETE FROM notes_fts WHERE note_id = old.id;
    INSERT INTO notes_fts(note_id, title, content_md, transcript, topics)
    VALUES (new.id, new.title, new.content_md, coalesce(new.transcript, ''),
        coalesce((SELECT group_concat(j.value, ' ') FROM note_analysis a, json_each(a.topics) j
                  WHERE a.note_id = new.id AND json_valid(a.topics)), ''));
END;
CREATE TRIGGER notes_fts_ad AFTER DELETE ON notes BEGIN
    DELETE FROM notes_fts WHERE note_id = old.id;
END;
CREATE TRIGGER analysis_fts_ai AFTER INSERT ON note_analysis BEGIN
    UPDATE notes_fts SET topics = CASE WHEN json_valid(new.topics)
        THEN coalesce((SELECT group_concat(value, ' ') FROM json_each(new.topics)), '') ELSE '' END
    WHERE note_id = new.note_id;
END;
CREATE TRIGGER analysis_fts_au AFTER UPDATE OF topics ON note_analysis BEGIN
    UPDATE notes_fts SET topics = CASE WHEN json_valid(new.topics)
        THEN coalesce((SELECT group_concat(value, ' ') FROM json_each(new.topics)), '') ELSE '' END
    WHERE note_id = new.note_id;
END;
CREATE TRIGGER analysis_fts_ad AFTER DELETE ON note_analysis BEGIN
    UPDATE notes_fts SET topics = '' WHERE note_id = old.note_id;
END;

-- ---- Donnees initiales ----
INSERT INTO projects (id, name, color, icon, description, is_default, created_at, updated_at)
VALUES ('00000000-0000-4000-8000-000000000001', 'ai-note', '#6366f1', 'inbox', '', 1,
        strftime('%Y-%m-%dT%H:%M:%fZ','now'), strftime('%Y-%m-%dT%H:%M:%fZ','now'));

INSERT INTO kanban_columns (id, project_id, name, status_key, position)
SELECT lower(hex(randomblob(16))), '00000000-0000-4000-8000-000000000001', NULL, s.k, s.p
FROM (SELECT 'proposed' AS k, 0 AS p UNION ALL SELECT 'todo', 1 UNION ALL SELECT 'in_progress', 2
      UNION ALL SELECT 'blocked', 3 UNION ALL SELECT 'done', 4 UNION ALL SELECT 'cancelled', 5) s;

INSERT INTO ai_profiles (id, step, kind, base_url, model, secret_ref, params, fallback_profile_id) VALUES
 ('llm-backup', 'llm', 'openai_compatible_chat', 'https://router.huggingface.co/v1',
  'meta-llama/Llama-3.3-70B-Instruct', 'hf_token',
  '{"temperature":0.2,"max_tokens":2000,"timeout_s":60,"json_mode":true}', NULL),
 ('llm-default', 'llm', 'openai_compatible_chat', 'https://router.huggingface.co/v1',
  'Qwen/Qwen2.5-72B-Instruct', 'hf_token',
  '{"temperature":0.2,"max_tokens":2000,"timeout_s":60,"json_mode":true}', 'llm-backup'),
 ('stt-default', 'stt', 'hf_asr', 'https://router.huggingface.co/hf-inference/models',
  'openai/whisper-large-v3', 'hf_token',
  '{"timeout_s":120,"return_timestamps":true,"language":"auto"}', NULL);
