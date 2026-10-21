import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, type NoteSummary, type Task } from "../../lib/api";

export type SearchItem = { type: "note"; note: NoteSummary } | { type: "task"; task: Task };

export function useDebounced<T>(value: T, ms = 200): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = setTimeout(() => setV(value), ms);
    return () => clearTimeout(id);
  }, [value, ms]);
  return v;
}

/** Notes (FTS5, extraits surlignes) + taches dont le titre contient la requete. */
export function useSearch(query: string, projectId?: string) {
  const q = useDebounced(query.trim());
  const notes = useQuery({ queryKey: ["notes", "search", q, projectId], queryFn: () => api.notes.search(q, projectId, 30), enabled: !!q });
  // ponytail: filtre cote client sur <= 2000 taches ; ajouter une commande SQL LIKE si la base grossit.
  const pool = useQuery({
    queryKey: ["tasks", "search-pool", projectId],
    queryFn: () => api.tasks.list({ include_done: true, project_id: projectId, limit: 2000 }),
    enabled: !!q,
  });
  const needle = q.toLowerCase();
  const tasks = q ? (pool.data ?? []).filter((x) => x.title.toLowerCase().includes(needle)).slice(0, 10) : [];
  const items: SearchItem[] = [
    ...(q ? (notes.data ?? []).map((note) => ({ type: "note", note }) as const) : []),
    ...tasks.map((task) => ({ type: "task", task }) as const),
  ];
  return { q, items, loading: !!q && (notes.isLoading || pool.isLoading) };
}
