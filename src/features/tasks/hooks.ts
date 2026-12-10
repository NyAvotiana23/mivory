import { useQuery } from "@tanstack/react-query";
import { api } from "../../lib/api";
import i18n from "../../i18n";
import { toast, toastError } from "../../components/ui";
import { q } from "../../lib/queries";

export function useProjects() {
  return useQuery(q.projects.list());
}

/** Drapeau `tasks.auto_accept` (colonne « Proposee » masquee quand vide). */
export function useAutoAccept() {
  const { data } = useQuery(q.settings.flags());
  return data?.find((f) => f.key === "tasks.auto_accept")?.enabled ?? true;
}

/** Suppression douce d'une tache, avec « Annuler » dans le toast (F-TASK-04). */
export async function deleteTask(id: string) {
  await api.tasks.delete(id);
  toast("info", i18n.t("tasks.deleted"), undefined, {
    label: i18n.t("tasks.undo"),
    run: () => void api.tasks.restore(id).catch(toastError),
  });
}
