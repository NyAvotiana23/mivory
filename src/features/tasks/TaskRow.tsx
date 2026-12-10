import clsx from "clsx";
import { useMutation } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ListChecks, Trash2 } from "lucide-react";
import { api, type Task } from "../../lib/api";
import { formatDate, todayISO } from "../../lib/dates";
import { Badge, Muted, PriorityBadge, ProjectDot, toastError } from "../../components/ui";
import { openTask } from "./bus";

export function AiBadge() {
  const { t } = useTranslation();
  return <Badge tone="accent" className="shrink-0"><span title={t("tasks.aiHint")}>{t("tasks.aiBadge")}</span></Badge>;
}

export function DueLabel({ task }: { task: Task }) {
  const { t } = useTranslation();
  if (!task.due_date) return null;
  const late = task.due_date < todayISO() && task.status !== "done" && task.status !== "cancelled";
  const label = task.due_time ? `${formatDate(task.due_date)} ${task.due_time}` : formatDate(task.due_date);
  return (
    <span className={clsx("shrink-0 font-mono text-xs tabular-nums", late ? "text-red-700 dark:text-red-400" : "text-ink-3")} title={t("tasks.dueOn", { date: label })}>
      {label}
    </span>
  );
}

/** Ligne de tache dense : case, titre, meta. Clic = detail. `onDelete` affiche une suppression rapide. */
export function TaskRow({ task, showProject, onDelete }: { task: Task; showProject?: boolean; onDelete?: () => void }) {
  const { t } = useTranslation();
  const done = task.status === "done";
  const toggle = useMutation({
    mutationFn: () => api.tasks.update(task.id, { status: done ? "todo" : "done" }),
    onError: toastError,
  });
  return (
    <div className="group flex items-center gap-2.5 rounded-lg px-2 py-1.5 hover:bg-hover">
      <input
        type="checkbox"
        checked={done}
        onChange={() => toggle.mutate()}
        aria-label={done ? t("tasks.reopen") : t("tasks.markDone")}
        className="size-4 shrink-0 rounded border-line-strong accent-accent"
      />
      <button
        type="button"
        onClick={() => openTask(task.id)}
        aria-label={t("tasks.openTask", { title: task.title })}
        className="flex min-w-0 flex-1 items-center gap-2 text-left"
      >
        <span className={clsx("truncate", done && "text-ink-3 line-through decoration-ink-3")}>{task.title}</span>
        {task.origin === "ai" && <AiBadge />}
        {task.subtask_total > 0 && (
          <span className="flex shrink-0 items-center gap-1 font-mono text-xs text-ink-3 tabular-nums" title={t("tasks.subtaskProgress", { done: task.subtask_done, total: task.subtask_total })}>
            <ListChecks size={12} aria-hidden /> {task.subtask_done}/{task.subtask_total}
          </span>
        )}
        {task.tags.slice(0, 2).map((x) => (
          <span key={x} className="hidden shrink-0 text-xs text-ink-3 sm:inline">#{x}</span>
        ))}
      </button>
      {showProject && (
        <span className="flex max-w-32 shrink-0 items-center gap-1.5 text-xs text-ink-3">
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
          className="rounded-md p-1 text-ink-3 opacity-0 group-hover:opacity-100 hover:text-red-600 focus-visible:opacity-100"
        >
          <Trash2 size={14} />
        </button>
      )}
    </div>
  );
}

/** Liste de TaskRow, ou texte `empty` si vide. */
export function TaskList({ tasks, empty, showProject, onDelete }: { tasks: Task[]; empty: string; showProject?: boolean; onDelete?: (t: Task) => void }) {
  if (!tasks.length) return empty ? <Muted>{empty}</Muted> : null;
  return <div className="flex flex-col">{tasks.map((x) => <TaskRow key={x.id} task={x} showProject={showProject} onDelete={onDelete && (() => onDelete(x))} />)}</div>;
}
