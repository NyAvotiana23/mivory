import { useQuery } from "@tanstack/react-query";
import { api } from "../../lib/api";

export function useProjects() {
  return useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });
}

/** Drapeau `tasks.auto_accept` (colonne « Proposee » masquee quand vide). */
export function useAutoAccept() {
  const { data } = useQuery({ queryKey: ["settings", "flags"], queryFn: api.flags.getAll });
  return data?.find((f) => f.key === "tasks.auto_accept")?.enabled ?? true;
}
