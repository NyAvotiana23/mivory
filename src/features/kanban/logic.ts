import type { KanbanColumn, Task } from "../../lib/api";

export type Sort = "manual" | "priority" | "due";

/** Position flottante entre deux voisins (insertion sans renumeroter). */
export function positionBetween(prev?: number, next?: number): number {
  if (prev == null && next == null) return 1024;
  if (prev == null) return next! / 2;
  if (next == null) return prev + 1024;
  return (prev + next) / 2;
}

/**
 * Position a donner a `activeId` lache sur la carte `overId` (ou en fin de colonne si null).
 * `cards` = cartes ordonnees de la colonne cible (la carte active y figure si meme colonne).
 */
export function dropPosition(cards: { id: string; position: number }[], activeId: string, overId: string | null): number {
  const rest = cards.filter((c) => c.id !== activeId);
  if (overId == null) return positionBetween(rest.at(-1)?.position, undefined);
  const overIdx = rest.findIndex((c) => c.id === overId);
  const activeIdx = cards.findIndex((c) => c.id === activeId);
  const overOrig = cards.findIndex((c) => c.id === overId);
  // Descente dans la meme colonne : apres la carte survolee ; sinon avant.
  const idx = activeIdx !== -1 && activeIdx < overOrig ? overIdx + 1 : overIdx;
  return positionBetween(rest[idx - 1]?.position, rest[idx]?.position);
}

/** Repartit les taches par colonne (colonne explicite, sinon premiere colonne du meme statut). */
export function assignColumns(columns: KanbanColumn[], tasks: Task[]): Map<string, Task[]> {
  const out = new Map<string, Task[]>(columns.map((c) => [c.id, []]));
  for (const t of tasks) {
    const col = columns.find((c) => c.id === t.column_id) ?? columns.find((c) => c.status_key === t.status);
    if (col) out.get(col.id)!.push(t);
  }
  return out;
}

export function sortCards(tasks: Task[], sort: Sort): Task[] {
  const by =
    sort === "priority"
      ? (a: Task, b: Task) => a.priority - b.priority || a.position - b.position
      : sort === "due"
        ? (a: Task, b: Task) => (a.due_date ?? "9999").localeCompare(b.due_date ?? "9999") || a.priority - b.priority
        : (a: Task, b: Task) => a.position - b.position;
  return [...tasks].sort(by);
}

/** Colonnes affichees : masquees exclues ; « Proposee » cachee si auto-accept actif et colonne vide (F-TASK-05). */
export function visibleColumns(columns: KanbanColumn[], byCol: Map<string, Task[]>, autoAccept: boolean): KanbanColumn[] {
  return columns.filter((c) => !c.hidden && !(autoAccept && c.status_key === "proposed" && !byCol.get(c.id)?.length));
}
