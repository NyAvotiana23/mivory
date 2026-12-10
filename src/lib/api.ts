// Wrappers types des commandes Tauri. Convention : arguments en snake_case.
// Ajouter ses propres wrappers a la suite (edition additive uniquement).
import { invoke } from "@tauri-apps/api/core";

/** Message lisible d'une erreur de commande (AppError arrive en string, une exception JS en Error). */
export function errMsg(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

// ---------- Types partages ----------
export type TaskStatus = "proposed" | "todo" | "in_progress" | "blocked" | "done" | "cancelled";
export const TASK_STATUSES: TaskStatus[] = ["proposed", "todo", "in_progress", "blocked", "done", "cancelled"];
export type Priority = 1 | 2 | 3 | 4;
export type NoteKind = "voice" | "text";
export type NoteStatus =
  | "recording" | "saved" | "transcribing" | "transcribed" | "analyzing" | "analyzed" | "error_stt" | "error_llm";
export type Lang = "fr" | "mg" | "en";

export interface Project {
  id: string;
  name: string;
  color: string;
  icon: string;
  description: string;
  is_default: boolean;
  is_favorite: boolean;
  is_archived: boolean;
  created_at: string;
  updated_at: string;
  note_count: number;
  task_count: number;
}

export interface Note {
  id: string;
  project_id: string;
  kind: NoteKind;
  status: NoteStatus;
  title: string;
  transcript: string | null;
  content_md: string;
  language: string | null;
  language_confirmed: boolean;
  transcript_verified: boolean;
  captured_at: string;
  updated_at: string;
  archived_at: string | null;
  deleted_at: string | null;
  ai_error: string | null;
}

export interface NoteSummary {
  id: string;
  project_id: string;
  kind: NoteKind;
  status: NoteStatus;
  title: string;
  language: string | null;
  transcript_verified: boolean;
  captured_at: string;
  updated_at: string;
  archived_at: string | null;
  deleted_at: string | null;
  ai_error: string | null;
  summary: string | null;
  category: string | null;
  duration_ms: number | null;
  /** Liste : debut de la redaction. Recherche : correspondances entre \u0001 et \u0002. */
  snippet: string;
}

export interface AudioFile {
  note_id: string;
  path: string;
  duration_ms: number;
  sample_rate: number;
  codec: string;
  sha256: string | null;
  input_device: string | null;
  size_bytes: number;
  created_at: string;
}

export interface NoteAnalysis {
  note_id: string;
  summary: string;
  category: string | null;
  topics: string[];
  open_questions: string[];
  profile_id: string | null;
  model: string | null;
  created_at: string;
}

export interface NoteDetail {
  note: Note;
  audio: AudioFile | null;
  analysis: NoteAnalysis | null;
  tasks: Task[];
}

export interface NoteVersion {
  id: number;
  note_id: string;
  content_md: string;
  created_at: string;
}

export interface NoteFilters {
  project_id?: string;
  from?: string;
  to?: string;
  language?: string;
  category?: string;
  topic?: string;
  kind?: NoteKind;
  status?: NoteStatus;
  archived?: boolean;
  trashed?: boolean;
  limit?: number;
  offset?: number;
}

export interface Task {
  id: string;
  project_id: string;
  source_note_id: string | null;
  title: string;
  description: string;
  status: TaskStatus;
  column_id: string | null;
  priority: Priority;
  due_date: string | null;
  /** HH:MM (heure locale) ; seulement avec due_date. */
  due_time: string | null;
  planned_date: string | null;
  estimate_min: number | null;
  origin: "ai" | "manual";
  user_edited: boolean;
  position: number;
  tags: string[];
  reasoning: string | null;
  created_at: string;
  updated_at: string;
  completed_at: string | null;
  deleted_at: string | null;
  subtask_total: number;
  subtask_done: number;
  source_note_title: string | null;
  project_name: string;
  project_color: string;
}

export interface Subtask {
  id: string;
  task_id: string;
  title: string;
  done: boolean;
  position: number;
}

export interface LinkedNote {
  id: string;
  title: string;
  relation: "source" | "reference";
  captured_at: string;
}

export interface TaskDetail {
  task: Task;
  subtasks: Subtask[];
  notes: LinkedNote[];
}

export interface TaskFilters {
  project_id?: string;
  status?: TaskStatus[];
  priority?: number;
  tag?: string;
  origin?: "ai" | "manual";
  due_from?: string;
  due_to?: string;
  planned_from?: string;
  planned_to?: string;
  /** Jour local de fin (YYYY-MM-DD, inclus). */
  completed_from?: string;
  completed_to?: string;
  /** Texte contenu dans le titre. */
  query?: string;
  include_done?: boolean;
  note_id?: string;
  sort?: "priority" | "position" | "due";
  limit?: number;
}

export interface NewTask {
  project_id: string;
  title: string;
  description?: string;
  status?: TaskStatus;
  priority?: number;
  due_date?: string | null;
  due_time?: string | null;
  planned_date?: string | null;
  estimate_min?: number | null;
  tags?: string[];
  source_note_id?: string | null;
}

/** Champ absent = inchange ; null = effacer (dates, due_time, estimate_min). */
export interface TaskPatch {
  title?: string;
  description?: string;
  project_id?: string;
  status?: TaskStatus;
  priority?: number;
  due_date?: string | null;
  due_time?: string | null;
  planned_date?: string | null;
  estimate_min?: number | null;
  tags?: string[];
}

export interface KanbanColumn {
  id: string;
  project_id: string;
  /** null = libelle traduit depuis status_key */
  name: string | null;
  status_key: TaskStatus;
  position: number;
  hidden: boolean;
  wip_limit: number | null;
}

export interface MyDay { date: string; today: Task[]; overdue: Task[] }
export interface Progress { done: number; total: number; percent: number }
export interface Dashboard {
  date: string;
  today: Task[];
  overdue: Task[];
  recent_ai: Task[];
  recent_notes: NoteSummary[];
  error_notes: NoteSummary[];
  progress: Progress;
}
export interface Stats {
  done_per_week: { week: string; count: number }[];
  notes_per_project: { project_id: string; name: string; color: string; count: number }[];
  audio_minutes_per_language: { language: string; minutes: number }[];
}

export type DeleteMode = { mode: "trash" } | { mode: "move_to"; project_id: string };

export type SettingKind =
  | { type: "bool" }
  | { type: "int"; min: number; max: number }
  | { type: "float"; min: number; max: number }
  | { type: "str" }
  | { type: "enum"; values: string[] }
  | { type: "hotkey" }
  | { type: "time" }
  | { type: "email" }
  | { type: "str_list"; allowed: string[] }
  | { type: "object" };
export interface SettingDef { key: string; category: string; kind: SettingKind; default: unknown }
export interface FlagDef { key: string; default: boolean; description: string }
export interface SettingEntry { key: string; value: unknown; default: unknown; is_default: boolean }
export interface FlagEntry { key: string; description: string; enabled: boolean; default: boolean }
export interface RuntimeInfo {
  version: string; data_dir: string; audio_dir: string; safe_mode: boolean; no_widget: boolean; minimized: boolean;
}

// ---------- Projets ----------

// ---------- Recapitulatif, bibliotheque audio, donnees (chantier "donnees") ----------
export interface Rendered { subject: string; html: string; text: string; task_count: number; is_empty: boolean }
export interface DigestLogEntry {
  id: number; sent_at: string; status: "sent" | "error" | "skipped"; recipient: string | null;
  subject: string | null; error: string | null; task_count: number;
}
export interface AudioItem {
  note_id: string; title: string; project_id: string; project_name: string; project_color: string;
  language: string | null; verified: boolean; captured_at: string; duration_ms: number; size_bytes: number;
  path: string; input_device: string | null;
}
export interface AudioFilters {
  language?: string; project_id?: string; min_duration_ms?: number; max_duration_ms?: number;
  /** YYYY-MM-DD */ from?: string; to?: string; verified_only?: boolean;
}
export interface AudioStats { count: number; total_bytes: number; total_duration_ms: number; free_bytes: number | null }
export interface IntegrityIssue { note_id: string; path: string; problem: "missing" | "mismatch" }
export type ExportOpts = AudioFilters & { dest: string; zip: boolean };
export interface ExportResult { exported: number; skipped: number; path: string }
export interface MoveResult { moved: number; missing: number }
export interface FileFilter { name: string; extensions: string[] }

export const api = {
  projects: {
    list: (include_archived = false) => invoke<Project[]>("projects_list", { include_archived }),
    get: (id: string) => invoke<Project>("projects_get", { id }),
    getDefault: () => invoke<Project>("projects_get_default"),
    create: (input: { name: string; color?: string; icon?: string; description?: string }) =>
      invoke<Project>("projects_create", { input }),
    update: (id: string, patch: { name?: string; color?: string; icon?: string; description?: string; is_favorite?: boolean }) =>
      invoke<Project>("projects_update", { id, patch }),
    archive: (id: string, archived: boolean) => invoke<Project>("projects_archive", { id, archived }),
    delete: (id: string, mode: DeleteMode) => invoke<void>("projects_delete", { id, mode }),
  },

  // ---------- Notes ----------
  notes: {
    list: (filters?: NoteFilters) => invoke<NoteSummary[]>("notes_list", { filters }),
    get: (id: string) => invoke<NoteDetail>("notes_get", { id }),
    createText: (project_id: string, content: string) => invoke<Note>("notes_create_text", { project_id, content }),
    updateContent: (id: string, content: string) => invoke<Note>("notes_update_content", { id, content }),
    listVersions: (id: string) => invoke<NoteVersion[]>("notes_list_versions", { id }),
    restoreVersion: (id: string, version_id: number) => invoke<Note>("notes_restore_version", { id, version_id }),
    move: (id: string, project_id: string) => invoke<Note>("notes_move", { id, project_id }),
    archive: (id: string, archived: boolean) => invoke<Note>("notes_archive", { id, archived }),
    trash: (id: string) => invoke<void>("notes_trash", { id }),
    restore: (id: string) => invoke<Note>("notes_restore", { id }),
    emptyTrash: () => invoke<{ notes: number; audio_files: number; tasks: number; failed: number }>("notes_empty_trash"),
    setVerified: (id: string, verified: boolean) => invoke<Note>("notes_set_verified", { id, verified }),
    setLanguage: (id: string, language: string) => invoke<Note>("notes_set_language", { id, language }),
    search: (query: string, project_id?: string, limit?: number) =>
      invoke<NoteSummary[]>("notes_search", { query, project_id, limit }),
    exportMarkdown: (dest: string, target: { note_id?: string; project_id?: string }) =>
      invoke<string>("notes_export_markdown", { note_id: target.note_id, project_id: target.project_id, dest }),
  },

  // ---------- Taches ----------
  tasks: {
    list: (filters?: TaskFilters) => invoke<Task[]>("tasks_list", { filters }),
    get: (id: string) => invoke<TaskDetail>("tasks_get", { id }),
    create: (input: NewTask) => invoke<Task>("tasks_create", { input }),
    update: (id: string, patch: TaskPatch) => invoke<Task>("tasks_update", { id, patch }),
    /** Une colonne cible fixe le statut. `position` = valeur flottante entre voisins. */
    move: (id: string, to: { column_id?: string; status?: TaskStatus; position?: number }) =>
      invoke<Task>("tasks_move", { id, to }),
    delete: (id: string) => invoke<void>("tasks_delete", { id }),
    restore: (id: string) => invoke<Task>("tasks_restore", { id }),
    linkNote: (task_id: string, note_id: string) => invoke<void>("tasks_link_note", { task_id, note_id }),
    unlinkNote: (task_id: string, note_id: string) => invoke<void>("tasks_unlink_note", { task_id, note_id }),
    myDay: (date?: string, project_id?: string) => invoke<MyDay>("tasks_my_day", { date, project_id }),
    recentAi: (days = 7, project_id?: string) => invoke<Task[]>("tasks_recent_ai", { days, project_id }),
  },
  subtasks: {
    create: (task_id: string, title: string) => invoke<Subtask>("subtasks_create", { task_id, title }),
    update: (id: string, patch: { title?: string; done?: boolean }) => invoke<Subtask>("subtasks_update", { id, ...patch }),
    delete: (id: string) => invoke<void>("subtasks_delete", { id }),
  },
  dashboard: (project_id?: string, date?: string) => invoke<Dashboard>("dashboard_get", { project_id, date }),
  stats: (project_id?: string) => invoke<Stats>("stats_get", { project_id }),

  // ---------- Kanban ----------
  kanban: {
    listColumns: (project_id: string) => invoke<KanbanColumn[]>("kanban_list_columns", { project_id }),
    createColumn: (project_id: string, name: string, status_key: TaskStatus) =>
      invoke<KanbanColumn>("kanban_create_column", { project_id, name, status_key }),
    renameColumn: (id: string, name: string | null) => invoke<KanbanColumn>("kanban_rename_column", { id, name }),
    reorderColumns: (project_id: string, ordered_ids: string[]) =>
      invoke<KanbanColumn[]>("kanban_reorder_columns", { project_id, ordered_ids }),
    setColumnHidden: (id: string, hidden: boolean) => invoke<KanbanColumn>("kanban_set_column_hidden", { id, hidden }),
    deleteColumn: (id: string) => invoke<void>("kanban_delete_column", { id }),
  },

  // ---------- Parametres, flags, secrets ----------
  settings: {
    schema: () => invoke<{ settings: SettingDef[]; flags: FlagDef[] }>("settings_schema"),
    getAll: () => invoke<SettingEntry[]>("settings_get_all"),
    set: (key: string, value: unknown) => invoke<unknown>("settings_set", { key, value }),
    reset: (key: string) => invoke<unknown>("settings_reset", { key }),
    exportTo: (path: string) => invoke<void>("settings_export", { path }),
    importFrom: (path: string) => invoke<{ applied: number; skipped: number }>("settings_import", { path }),
  },
  flags: {
    getAll: () => invoke<FlagEntry[]>("flags_get_all"),
    set: (key: string, enabled: boolean) => invoke<void>("flags_set", { key, enabled }),
    reset: (key: string) => invoke<void>("flags_reset", { key }),
  },
  secrets: {
    set: (key: string, value: string) => invoke<void>("secrets_set", { key, value }),
    delete: (key: string) => invoke<void>("secrets_delete", { key }),
    has: (key: string) => invoke<boolean>("secrets_has", { key }),
  },
  app: {
    runtimeInfo: () => invoke<RuntimeInfo>("app_runtime_info"),
    backupNow: () => invoke<string>("backup_now"),
    openFolder: (kind: "data" | "logs" | "audio" | "backups") => invoke<void>("app_open_folder", { kind }),
  },
  mcp: {
    tokenGet: () => invoke<string>("mcp_token_get"),
    tokenRegenerate: () => invoke<string>("mcp_token_regenerate"),
  },
  digest: {
    sendTest: () => invoke<string>("mail_send_test"),
    preview: () => invoke<Rendered>("digest_preview"),
    sendNow: () => invoke<{ status: "sent" | "skipped_empty"; subject: string | null }>("digest_send_now"),
    logList: (limit = 50) => invoke<DigestLogEntry[]>("digest_log_list", { limit }),
  },
  audio: {
    list: (filters?: AudioFilters) => invoke<AudioItem[]>("audio_library_list", { filters }),
    stats: () => invoke<AudioStats>("audio_library_stats"),
    integrityCheck: () => invoke<IntegrityIssue[]>("audio_integrity_check"),
    exportDataset: (opts: ExportOpts) => invoke<ExportResult>("audio_export_dataset", { opts }),
    moveDir: (new_dir: string) => invoke<MoveResult>("audio_move_dir", { new_dir }),
  },
  /**
   * Dialogues natifs ouverts cote Rust (S3). Retournent le chemin choisi, ou null si annule.
   * Les commandes d'export, d'import et de sauvegarde n'acceptent qu'un chemin obtenu ici, une seule fois.
   */
  dialog: {
    save: (default_name: string, filter?: FileFilter) =>
      invoke<string | null>("dialog_pick", { request: { kind: "save", default_name, filter } }),
    open: (filter?: FileFilter) => invoke<string | null>("dialog_pick", { request: { kind: "open", filter } }),
    folder: () => invoke<string | null>("dialog_pick", { request: { kind: "folder" } }),
  },
  data: {
    backupCreate: (path: string, include_audio: boolean) => invoke<string>("backup_create", { path, include_audio }),
    /** Valide le zip ; la restauration s'applique au prochain demarrage (relancer l'appli ensuite). */
    backupRestore: (path: string) => invoke<void>("backup_restore", { path }),
  },
};

// ---------- IA (commandes ajoutees par le chantier IA ; wrappers du chantier UI) ----------
export const aiRetry = (note_id: string) => invoke<void>("ai_retry", { note_id });
export const aiReanalyze = (note_id: string) => invoke<void>("ai_reanalyze", { note_id });
/** Prompt complet (consignes + schema + note) a coller dans une IA externe. */
export const aiManualPrompt = (note_id: string) => invoke<string>("ai_manual_prompt", { note_id });
/** Applique la reponse JSON collee ; retourne le nombre de taches creees. */
export const aiManualApply = (note_id: string, response: string) => invoke<number>("ai_manual_apply", { note_id, response });

// ---------- Capture (chantier capture) ----------
export interface InputDevice { name: string; is_default: boolean }
export const captureApi = {
  toggle: () => invoke<void>("capture_toggle"),
  start: () => invoke<void>("capture_start"),
  /** Retourne l'id de la note enregistree. */
  stop: () => invoke<string | null>("capture_stop"),
  cancel: () => invoke<void>("capture_cancel"),
  state: () => invoke<import("./events").RecordingState>("capture_state"),
  setProject: (project_id: string) => invoke<void>("capture_set_project", { project_id }),
  listDevices: () => invoke<InputDevice[]>("audio_list_devices"),
  levelTestStart: () => invoke<void>("audio_level_test_start"),
  levelTestStop: () => invoke<void>("audio_level_test_stop"),
  /** Valide un raccourci ; retourne la forme normalisee ou rejette avec un message clair. */
  validateHotkey: (combo: string, key?: string) => invoke<string>("hotkeys_validate", { combo, key }),
  widget: {
    setExpanded: (expanded: boolean, persist = false) => invoke<void>("widget_set_expanded", { expanded, persist }),
    resetPosition: () => invoke<void>("widget_reset_position"),
    savePosition: () => invoke<void>("widget_save_position"),
    hide: () => invoke<void>("widget_hide"),
  },
  openMain: (route?: string) => invoke<void>("window_open_main", { route }),
  openQuickNote: () => invoke<void>("window_open_quick_note"),
  notifySaved: (project_id: string, note_id: string) => invoke<void>("capture_notify_saved", { project_id, note_id }),
};

// ---------- Pipeline IA : profils, prompt, dictionnaire (chantier IA) ----------
export type AiStep = "stt" | "llm";
export type AiKind = "hf_asr" | "openai_compatible_chat" | "openai_compatible_stt" | "local_whisper" | "anthropic";
export const AI_KINDS: Record<AiStep, AiKind[]> = {
  stt: ["local_whisper", "hf_asr", "openai_compatible_stt"],
  llm: ["openai_compatible_chat", "anthropic"],
};
export interface AiProfile {
  id: string;
  step: AiStep;
  kind: AiKind;
  base_url: string | null;
  model: string;
  /** Nom de la cle dans le Gestionnaire d'identifiants ; la valeur n'est jamais renvoyee. */
  secret_ref: string | null;
  params: Record<string, unknown>;
  fallback_profile_id: string | null;
}
export interface AiTestResult { ok: boolean; latency_ms: number; output: string | null; error: string | null }
export interface AiPromptInfo { content: string; is_default: boolean; default_content: string }
export interface JobsStatus { pending: number; running: number; failed: number }

export const aiApi = {
  profiles: {
    list: () => invoke<AiProfile[]>("ai_profiles_list"),
    /** `id` vide = genere par le backend. */
    create: (profile: AiProfile) => invoke<AiProfile>("ai_profiles_create", { profile }),
    update: (profile: AiProfile) => invoke<AiProfile>("ai_profiles_update", { profile }),
    delete: (id: string) => invoke<void>("ai_profiles_delete", { id }),
    test: (id: string) => invoke<AiTestResult>("ai_profile_test", { id }),
  },
  prompt: {
    get: () => invoke<AiPromptInfo>("ai_prompt_get"),
    set: (content: string) => invoke<AiPromptInfo>("ai_prompt_set", { content }),
    reset: () => invoke<AiPromptInfo>("ai_prompt_reset"),
  },
  dictionary: {
    list: () => invoke<string[]>("dictionary_list"),
    set: (terms: string[]) => invoke<string[]>("dictionary_set", { terms }),
  },
  jobsStatus: () => invoke<JobsStatus>("jobs_status"),
};
