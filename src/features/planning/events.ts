import type { NoteSummary, Task } from "../../lib/api";
import { toISODate } from "../../lib/dates";

export interface Layers { notes: boolean; due: boolean; planned: boolean; done: boolean }
export type EventKind = "note" | "due" | "planned" | "done";

export interface CalEvent {
  id: string;
  title: string;
  /** ISO : horodatage (notes) ou date YYYY-MM-DD (taches, journee entiere) */
  start: string;
  allDay: boolean;
  color: string;
  kind: EventKind;
  refId: string;
  /** seules les taches planifiees se deplacent (F-PLAN-05) */
  startEditable: boolean;
  classNames: string[];
  summary?: string | null;
  language?: string | null;
  projectName?: string;
}

const FALLBACK = "#6366f1";

/** Fusionne notes et taches en evenements calendrier selon les calques actifs. `range` = jours inclus (YYYY-MM-DD). */
export function buildEvents(args: {
  notes: NoteSummary[];
  tasks: Task[];
  layers: Layers;
  range: { from: string; to: string };
  colorOf: (projectId: string) => string | undefined;
  nameOf?: (projectId: string) => string | undefined;
  dueLabel: (title: string) => string;
  untitled: string;
}): CalEvent[] {
  const { notes, tasks, layers, range, colorOf, nameOf, dueLabel, untitled } = args;
  const out: CalEvent[] = [];
  const inRange = (d: string) => d >= range.from && d <= range.to;

  if (layers.notes) {
    for (const n of notes) {
      out.push({
        id: "note:" + n.id, title: n.title || untitled, start: n.captured_at, allDay: false,
        color: colorOf(n.project_id) ?? FALLBACK, kind: "note", refId: n.id, startEditable: false,
        classNames: ["ev-note"], summary: n.summary ?? n.snippet, language: n.language, projectName: nameOf?.(n.project_id),
      });
    }
  }
  for (const t of tasks) {
    const color = t.project_color || colorOf(t.project_id) || FALLBACK;
    const base = { color, refId: t.id, allDay: true, projectName: t.project_name, summary: t.description, language: null as string | null };
    if (t.status === "done") {
      const day = t.completed_at ? toISODate(new Date(t.completed_at)) : null;
      if (layers.done && day && inRange(day)) {
        out.push({ ...base, id: "done:" + t.id, title: t.title, start: day, kind: "done", startEditable: false, classNames: ["ev-done"] });
      }
      continue;
    }
    if (t.status === "cancelled") continue;
    if (layers.planned && t.planned_date && inRange(t.planned_date)) {
      out.push({ ...base, id: "planned:" + t.id, title: t.title, start: t.planned_date, kind: "planned", startEditable: true, classNames: ["ev-planned"] });
    }
    if (layers.due && t.due_date && inRange(t.due_date)) {
      out.push({ ...base, id: "due:" + t.id, title: dueLabel(t.title), start: t.due_date, kind: "due", startEditable: false, classNames: ["ev-due"] });
    }
  }
  return out;
}
