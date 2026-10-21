import type { ReactNode } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api, type Task } from "../../lib/api";
import { toast } from "../../components/ui";
import { TaskRow } from "../tasks/TaskRow";
import { NoteRow } from "../notes/noteUi";
import { StatsPanel } from "./StatsPanel";

export function Block({ title, count, children, className }: { title: string; count?: number; children: ReactNode; className?: string }) {
  return (
    <section aria-label={title} className={"rounded-xl border border-zinc-200 bg-white p-3 dark:border-zinc-800 dark:bg-zinc-900 " + (className ?? "")}>
      <h2 className="mb-1.5 flex items-center gap-2 px-2 text-sm font-semibold">
        {title}
        {count != null && count > 0 && <span className="rounded-full bg-zinc-100 px-1.5 text-xs font-normal text-zinc-600 dark:bg-zinc-800 dark:text-zinc-400">{count}</span>}
      </h2>
      {children}
    </section>
  );
}

export const Muted = ({ children }: { children: ReactNode }) => <p className="px-2 py-3 text-sm text-zinc-500">{children}</p>;

export function TaskList({ tasks, empty, showProject, onDelete }: { tasks: Task[]; empty: string; showProject?: boolean; onDelete?: (t: Task) => void }) {
  if (!tasks.length) return <Muted>{empty}</Muted>;
  return <div className="flex flex-col">{tasks.map((x) => <TaskRow key={x.id} task={x} showProject={showProject} onDelete={onDelete && (() => onDelete(x))} />)}</div>;
}

/** Bloc « Creees par l'IA recemment » avec suppression rapide (F-TASK-04). */
export function RecentAiBlock({ tasks, showProject }: { tasks: Task[]; showProject?: boolean }) {
  const { t } = useTranslation();
  const del = useMutation({ mutationFn: (x: Task) => api.tasks.delete(x.id), onError: (e) => toast("error", String(e)) });
  return (
    <Block title={t("dashboard.recentAi")} count={tasks.length}>
      <TaskList tasks={tasks} empty={t("dashboard.emptyRecentAi")} showProject={showProject} onDelete={(x) => del.mutate(x)} />
      {tasks.length > 0 && <p className="px-2 pt-1 text-xs text-zinc-500">{t("tasks.recentAiHint")}</p>}
    </Block>
  );
}

/** Tableau de bord general (sans projectId) ou projet (avec avancement). */
export default function DashboardView({ projectId }: { projectId?: string }) {
  const { t } = useTranslation();
  const { data, isLoading } = useQuery({ queryKey: ["dashboard", "get", projectId ?? "all"], queryFn: () => api.dashboard(projectId) });
  const all = !projectId;

  if (isLoading || !data) {
    return <div className="grid gap-4 py-4 lg:grid-cols-2" aria-busy>{[0, 1, 2, 3].map((i) => <div key={i} className="h-40 animate-pulse rounded-xl bg-zinc-100 dark:bg-zinc-800" />)}</div>;
  }
  const { progress } = data;
  return (
    <div className="flex flex-col gap-4 py-4">
      {!all && (
        <section aria-label={t("dashboard.progress")} className="rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
          <div className="flex items-baseline justify-between">
            <h2 className="text-sm font-semibold">{t("dashboard.progress")}</h2>
            <span className="text-2xl font-semibold tabular-nums">{progress.percent}%</span>
          </div>
          <div
            role="progressbar"
            aria-valuenow={progress.percent}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-label={t("dashboard.progress")}
            className="mt-2 h-2 overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-800"
          >
            <div className="h-full rounded-full bg-indigo-600 transition-[width]" style={{ width: `${progress.percent}%` }} />
          </div>
          <p className="mt-1.5 text-xs text-zinc-500">{t("dashboard.progressOf", { done: progress.done, total: progress.total })}</p>
        </section>
      )}
      <div className="grid gap-4 lg:grid-cols-2">
        <Block title={t("dashboard.today")} count={data.today.length}>
          <TaskList tasks={data.today} empty={t("dashboard.emptyToday")} showProject={all} />
        </Block>
        <Block title={t("dashboard.overdue")} count={data.overdue.length}>
          <TaskList tasks={data.overdue} empty={t("dashboard.emptyOverdue")} showProject={all} />
        </Block>
        <RecentAiBlock tasks={data.recent_ai} showProject={all} />
        <Block title={t("dashboard.errorNotes")} count={data.error_notes.length}>
          {data.error_notes.length ? data.error_notes.map((n) => <NoteRow key={n.id} note={n} />) : <Muted>{t("dashboard.emptyErrors")}</Muted>}
        </Block>
        <Block title={t("dashboard.recentNotes")} className="lg:col-span-2">
          {data.recent_notes.length ? (
            <div className="grid gap-x-4 lg:grid-cols-2">{data.recent_notes.slice(0, 6).map((n) => <NoteRow key={n.id} note={n} />)}</div>
          ) : (
            <Muted>{t("dashboard.emptyNotes")}</Muted>
          )}
        </Block>
      </div>
      <StatsPanel projectId={projectId} />
    </div>
  );
}
