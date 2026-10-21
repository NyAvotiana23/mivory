import clsx from "clsx";
import { useMutation } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ListChecks, Trash2 } from "lucide-react";
import { api, type Task } from "../../lib/api";
import { formatDate, todayISO } from "../../lib/dates";
import { Badge, PriorityBadge, ProjectDot, toast } from "../../components/ui";
import { openTask } from "./bus";

export function AiBadge() {
  const { t } = useTranslation();
  return <Badge tone="accent" className="shrink-0"><span title={t("tasks.aiHint")}>{t("tasks.aiBadge")}</span></Badge>;
}

export function DueLabel({ task }: { task: Task }) {
  const { t } = useTranslation();
  if (!task.due_date) return null;
  const late = task.due_date < todayISO() && task.status !== "done" && task.status !== "cancelled";
  return (
    <span className={clsx("shrink-0 text-xs", late ? "font-medium text-red-600 dark:text-red-400" : "text-zinc-500")} title={t("tasks.dueOn", { date: formatDate(task.due_date) })}>
      {formatDate(task.due_date)}
    </span>
  );
}

/** Ligne de tache dense : case, titre, meta. Clic = detail. `onDelete` affiche une suppression rapide. */
export function TaskRow({ task, showProject, onDelete }: { task: Task; showProject?: boolean; onDelete?: () => void }) {
  const { t } = useTranslation();
  const done = task.status === "done";
  const toggle = useMutation({
    mutationFn: () => api.tasks.update(task.id, { status: done ? "todo" : "done" }),
    onError: (e) => toast("error", String(e)),
  });
  return (
    <div className="group flex items-center gap-2.5 rounded-lg px-2 py-1.5 hover:bg-zinc-100 dark:hover:bg-zinc-800/60">
      <input
        type="checkbox"
        checked={done}
        onChange={() => toggle.mutate()}
        aria-label={done ? t("tasks.reopen") : t("tasks.markDone")}
        className="size-4 shrink-0 rounded border-zinc-300 accent-indigo-600"
      />
      <button
        type="button"
        onClick={() => openTask(task.id)}
        aria-label={t("tasks.openTask", { title: task.title })}
        className="flex min-w-0 flex-1 items-center gap-2 text-left"
      >
        <span className={clsx("truncate", done && "text-zinc-400 line-through")}>{task.title}</span>
        {task.origin === "ai" && <AiBadge />}
        {task.subtask_total > 0 && (
          <span className="flex shrink-0 items-center gap-1 text-xs text-zinc-500" title={t("tasks.subtaskProgress", { done: task.subtask_done, total: task.subtask_total })}>
            <ListChecks size={12} aria-hidden /> {task.subtask_done}/{task.subtask_total}
          </span>
        )}
        {task.tags.slice(0, 2).map((x) => (
          <span key={x} className="hidden shrink-0 text-xs text-zinc-500 sm:inline">#{x}</span>
        ))}
      </button>
      {showProject && (
        <span className="flex max-w-32 shrink-0 items-center gap-1.5 text-xs text-zinc-500">
          <ProjectDot color={task.project_color} /> <span className="truncate">{task.project_name}</span>
        </span>
      )}
      <DueLabel task={task} />
      <PriorityBadge priority={task.priority} />
      {onDelete && (
        <button
          type="button"
          onClick={onDelete}
          aria-label={t("tasks.delete")}
          title={t("tasks.delete")}
          className="rounded-md p-1 text-zinc-400 opacity-0 group-hover:opacity-100 hover:text-red-600 focus-visible:opacity-100"
        >
          <Trash2 size={14} />
        </button>
      )}
    </div>
  );
}
