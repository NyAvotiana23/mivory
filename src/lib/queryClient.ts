import { QueryClient } from "@tanstack/react-query";

export const queryClient = new QueryClient({
  defaultOptions: { queries: { staleTime: 5_000, refetchOnWindowFocus: false, retry: false } },
});

/**
 * Cles de requete racine par entite `data://changed`. Les features doivent prefixer leurs
 * cles avec l'une de ces valeurs : ["tasks", "list", filters], ["notes", id], ...
 * (une cle peut aussi combiner : le hook invalide tout ce qui commence par l'entite).
 */
export const ENTITIES = ["notes", "tasks", "projects", "settings", "kanban"] as const;
export type Entity = (typeof ENTITIES)[number];
