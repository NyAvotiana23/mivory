// Petit bus d'evenements fenetre : ouvre le detail / la creation d'une tache depuis n'importe quelle vue.
import type { NewTask } from "../../lib/api";

export const OPEN_TASK = "ai-note:open-task";
export const NEW_TASK = "ai-note:new-task";

export const openTask = (id: string) => window.dispatchEvent(new CustomEvent<string>(OPEN_TASK, { detail: id }));
export const openNewTask = (defaults: Partial<NewTask> = {}) =>
  window.dispatchEvent(new CustomEvent<Partial<NewTask>>(NEW_TASK, { detail: defaults }));
