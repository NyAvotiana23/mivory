import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import type { Task } from "../../lib/api";
import { q } from "../../lib/queries";
import { Muted, Panel, toastError } from "../../components/ui";
import { TaskList } from "../tasks/TaskRow";
import { deleteTask } from "../tasks/hooks";
import { NoteRow } from "../notes/noteUi";
import { StatsPanel } from "./StatsPanel";

/** Bloc « Creees par l'IA recemment » avec suppression rapide (F-TASK-04). */
function RecentAiPanel({ tasks, showProject, className }: { tasks: Task[]; showProject?: boolean; className?: string }) {
  const { t } = useTranslation();
  const del = useMutation({ mutationFn: (x: Task) => deleteTask(x.id), onError: toastError });
  return (
    <Panel list title={t("dashboard.recentAi")} count={tasks.length} className={className}>
      <TaskList tasks={tasks} empty={t("dashboard.emptyRecentAi")} showProject={showProject} onDelete={(x) => del.mutate(x)} />
      {tasks.length > 0 && <p className="px-2 pt-1 text-xs text-ink-3">{t("tasks.recentAiHint")}</p>}
    </Panel>
  );
}

/**
 * Tableau de bord general (sans projectId) ou projet (avec avancement).
 * Grille 2/3 + 1/3 : la colonne large porte ce qui se fait aujourd'hui, l'etroite ce qui attend.
 */
export default function DashboardView({ projectId }: { projectId?: string }) {
  const { t } = useTranslation();
  const { data, isLoading } = useQuery(q.dashboard.get(projectId));
  const all = !projectId;

  if (isLoading || !data) {
    return (
      <div className="grid gap-4 py-4 lg:grid-cols-3" aria-busy>
        <div className="h-48 rounded-xl bg-hover lg:col-span-2" />
        <div className="h-48 rounded-xl bg-hover" />
      </div>
    );
  }
  const { progress } = data;
  return (
    <div className="flex flex-col gap-4 py-4">
      {!all && (
        <Panel title={t("dashboard.progress")} hint={t("dashboard.progressOf", { done: progress.done, total: progress.total })}>
          <div className="flex items-center gap-4">
            <div
              role="progressbar"
              aria-valuenow={progress.percent}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-label={t("dashboard.progress")}
              className="h-1.5 flex-1 overflow-hidden rounded-full bg-hover"
            >
              <div className="h-full rounded-full bg-accent transition-[width] duration-300" style={{ width: `${progress.percent}%` }} />
            </div>
            <span className="font-mono text-xl text-ink tabular-nums">{progress.percent}%</span>
          </div>
        </Panel>
      )}
      <div className="grid items-start gap-4 lg:grid-cols-3">
        <Panel list title={t("dashboard.today")} count={data.today.length} className="lg:col-span-2">
          <TaskList tasks={data.today} empty={t("dashboard.emptyToday")} showProject={all} />
        </Panel>
        <Panel list title={t("dashboard.overdue")} count={data.overdue.length}>
          <TaskList tasks={data.overdue} empty={t("dashboard.emptyOverdue")} />
        </Panel>
        <RecentAiPanel tasks={data.recent_ai} showProject={all} className="lg:col-span-2" />
        <Panel list title={t("dashboard.errorNotes")} count={data.error_notes.length}>
          {data.error_notes.length ? data.error_notes.map((n) => <NoteRow key={n.id} note={n} />) : <Muted>{t("dashboard.emptyErrors")}</Muted>}
        </Panel>
        <Panel list title={t("dashboard.recentNotes")} className="lg:col-span-3">
          {data.recent_notes.length ? (
            <div className="grid gap-x-4 lg:grid-cols-2">{data.recent_notes.slice(0, 6).map((n) => <NoteRow key={n.id} note={n} />)}</div>
          ) : (
            <Muted>{t("dashboard.emptyNotes")}</Muted>
          )}
        </Panel>
      </div>
      <StatsPanel projectId={projectId} />
    </div>
  );
}
