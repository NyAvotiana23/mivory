// Catalogue unique des lectures backend pour TanStack Query.
// Regle : un composant ecrit `useQuery(q.projects.list())`, jamais une cle a la main.
// La cle commence toujours par une `Entity` (ou "dashboard") : c'est elle que `data://changed`
// invalide (lib/events.ts). Une cle mal ecrite ne serait plus jamais rafraichie, d'ou ce fichier.
import { queryOptions } from "@tanstack/react-query";
import { aiApi, api, captureApi } from "./api";
import type { AudioFilters, NoteFilters, TaskFilters } from "./api";
import type { Entity } from "./queryClient";

const key = <K extends readonly unknown[]>(entity: Entity | "dashboard", ...rest: K) => [entity, ...rest] as const;

export const q = {
  projects: {
    list: () => queryOptions({ queryKey: key("projects", "list"), queryFn: () => api.projects.list() }),
    get: (id: string) => queryOptions({ queryKey: key("projects", "get", id), queryFn: () => api.projects.get(id), enabled: !!id }),
    getDefault: () => queryOptions({ queryKey: key("projects", "default"), queryFn: api.projects.getDefault }),
  },
  tasks: {
    list: (f: TaskFilters = {}) => queryOptions({ queryKey: key("tasks", "list", f), queryFn: () => api.tasks.list(f) }),
    get: (id: string) => queryOptions({ queryKey: key("tasks", "get", id), queryFn: () => api.tasks.get(id), enabled: !!id }),
    /** `date` absent = aujourd'hui cote backend. */
    myDay: (date?: string) => queryOptions({ queryKey: key("tasks", "myday", date ?? "today"), queryFn: () => api.tasks.myDay(date) }),
  },
  notes: {
    list: (f: NoteFilters = {}) => queryOptions({ queryKey: key("notes", "list", f), queryFn: () => api.notes.list(f) }),
    get: (id: string) => queryOptions({ queryKey: key("notes", "get", id), queryFn: () => api.notes.get(id), enabled: !!id }),
    versions: (id: string) => queryOptions({ queryKey: key("notes", "versions", id), queryFn: () => api.notes.listVersions(id) }),
    search: (text: string, projectId?: string) =>
      queryOptions({ queryKey: key("notes", "search", text, projectId), queryFn: () => api.notes.search(text, projectId, 30), enabled: !!text }),
    audio: (f: AudioFilters) => queryOptions({ queryKey: key("notes", "audio", f), queryFn: () => api.audio.list(f) }),
    audioStats: () => queryOptions({ queryKey: key("notes", "audio-stats"), queryFn: api.audio.stats }),
  },
  kanban: {
    columns: (projectId: string) => queryOptions({ queryKey: key("kanban", "columns", projectId), queryFn: () => api.kanban.listColumns(projectId) }),
  },
  dashboard: {
    get: (projectId?: string) => queryOptions({ queryKey: key("dashboard", "get", projectId ?? "all"), queryFn: () => api.dashboard(projectId) }),
    stats: (projectId?: string) => queryOptions({ queryKey: key("dashboard", "stats", projectId ?? "all"), queryFn: () => api.stats(projectId) }),
  },
  settings: {
    all: () => queryOptions({ queryKey: key("settings", "all"), queryFn: api.settings.getAll }),
    schema: () => queryOptions({ queryKey: key("settings", "schema"), queryFn: api.settings.schema, staleTime: Infinity }),
    flags: () => queryOptions({ queryKey: key("settings", "flags"), queryFn: api.flags.getAll }),
    runtime: () => queryOptions({ queryKey: key("settings", "runtime"), queryFn: api.app.runtimeInfo }),
    hasSecret: (name: string) => queryOptions({ queryKey: key("settings", "secret", name), queryFn: () => api.secrets.has(name), enabled: !!name }),
    digestLog: () => queryOptions({ queryKey: key("settings", "digest-log"), queryFn: () => api.digest.logList(30) }),
    aiProfiles: () => queryOptions({ queryKey: key("settings", "ai-profiles"), queryFn: aiApi.profiles.list }),
    dictionary: () => queryOptions({ queryKey: key("settings", "dictionary"), queryFn: aiApi.dictionary.list }),
    aiPrompt: () => queryOptions({ queryKey: key("settings", "ai-prompt"), queryFn: aiApi.prompt.get }),
    mcpToken: () => queryOptions({ queryKey: key("settings", "mcp-token"), queryFn: api.mcp.tokenGet }),
    audioDevices: () => queryOptions({ queryKey: key("settings", "audio-devices"), queryFn: captureApi.listDevices, staleTime: 0 }),
  },
};
