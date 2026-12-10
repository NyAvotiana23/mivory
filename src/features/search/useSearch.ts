import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { type NoteSummary, type Task } from "../../lib/api";
import { q as queries } from "../../lib/queries";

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
  const text = useDebounced(query.trim());
  const notes = useQuery(queries.notes.search(text, projectId));
  const found = useQuery({ ...queries.tasks.list({ query: text, include_done: true, project_id: projectId, limit: 10 }), enabled: !!text });
  const tasks = text ? (found.data ?? []) : [];
  const items: SearchItem[] = [
    ...(text ? (notes.data ?? []).map((note) => ({ type: "note", note }) as const) : []),
    ...tasks.map((task) => ({ type: "task", task }) as const),
  ];
  return { q: text, items, loading: !!text && (notes.isLoading || found.isLoading) };
}
