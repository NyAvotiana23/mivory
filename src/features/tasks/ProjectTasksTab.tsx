import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Plus } from "lucide-react";
import { api, TASK_STATUSES, type Task, type TaskFilters, type TaskStatus } from "../../lib/api";
import { addDays, todayISO } from "../../lib/dates";
import { Button, Checkbox, EmptyState, Select } from "../../components/ui";
import { openNewTask } from "./bus";
import { TaskRow } from "./TaskRow";

export type DueFilter = "" | "overdue" | "today" | "week" | "none";

/** Filtre « echeance » applique cote client (les autres filtres sont cote SQL). */
export function matchesDue(t: Pick<Task, "due_date">, f: DueFilter, today = todayISO()): boolean {
  if (!f) return true;
  if (f === "none") return !t.due_date;
  if (!t.due_date) return false;
  if (f === "overdue") return t.due_date < today;
  if (f === "today") return t.due_date === today;
  return t.due_date >= today && t.due_date <= addDays(today, 7);
}

export default function ProjectTasksTab({ projectId }: { projectId: string }) {
  const { t } = useTranslation();
  const [priority, setPriority] = useState("");
  const [origin, setOrigin] = useState("");
  const [status, setStatus] = useState("");
  const [tag, setTag] = useState("");
  const [due, setDue] = useState<DueFilter>("");
  const [showDone, setShowDone] = useState(false);
  const [sort, setSort] = useState<NonNullable<TaskFilters["sort"]>>("priority");

  const filters: TaskFilters = {
    project_id: projectId,
    include_done: showDone,
    sort,
    ...(status ? { status: [status as TaskStatus] } : {}),
    ...(priority ? { priority: Number(priority) } : {}),
    ...(origin ? { origin: origin as "ai" | "manual" } : {}),
  };
  const { data: all = [], isLoading } = useQuery({ queryKey: ["tasks", "list", filters], queryFn: () => api.tasks.list(filters) });
  const tags = useMemo(() => [...new Set(all.flatMap((x) => x.tags))].sort(), [all]);
  const tasks = all.filter((x) => (!tag || x.tags.includes(tag)) && matchesDue(x, due));
  const dirty = priority || origin || status || tag || due;

  return (
    <div className="flex flex-col gap-4 py-4">
      <div className="flex flex-wrap items-end gap-2">
        <Select aria-label={t("tasks.priority")} className="w-auto!" value={priority} onChange={(e) => setPriority(e.target.value)}>
          <option value="">{t("tasks.filters.allPriorities")}</option>
          {[1, 2, 3, 4].map((p) => <option key={p} value={p}>P{p} {t(`priority.${p}`)}</option>)}
        </Select>
        <Select aria-label={t("tasks.status")} className="w-auto!" value={status} onChange={(e) => setStatus(e.target.value)}>
          <option value="">{t("tasks.filters.allStatuses")}</option>
          {TASK_STATUSES.map((s) => <option key={s} value={s}>{t(`status.${s}`)}</option>)}
        </Select>
        <Select aria-label={t("tasks.due")} className="w-auto!" value={due} onChange={(e) => setDue(e.target.value as DueFilter)}>
          <option value="">{t("tasks.filters.allDues")}</option>
          {(["overdue", "today", "week", "none"] as const).map((d) => <option key={d} value={d}>{t(`tasks.filters.due.${d}`)}</option>)}
        </Select>
        <Select aria-label={t("tasks.tags")} className="w-auto!" value={tag} onChange={(e) => setTag(e.target.value)}>
          <option value="">{t("tasks.filters.allTags")}</option>
          {tags.map((x) => <option key={x} value={x}>#{x}</option>)}
        </Select>
        <Select aria-label={t("tasks.filters.allOrigins")} className="w-auto!" value={origin} onChange={(e) => setOrigin(e.target.value)}>
          <option value="">{t("tasks.filters.allOrigins")}</option>
          <option value="ai">{t("tasks.filters.origin.ai")}</option>
          <option value="manual">{t("tasks.filters.origin.manual")}</option>
        </Select>
        <Select aria-label={t("tasks.sort.label")} className="w-auto!" value={sort} onChange={(e) => setSort(e.target.value as typeof sort)}>
          {(["priority", "due", "position"] as const).map((s) => <option key={s} value={s}>{t("tasks.sort.label")} : {t(`tasks.sort.${s}`)}</option>)}
        </Select>
        <Checkbox label={t("tasks.filters.showDone")} checked={showDone} onChange={(e) => setShowDone(e.target.checked)} />
        {dirty && (
          <Button variant="ghost" size="sm" onClick={() => { setPriority(""); setOrigin(""); setStatus(""); setTag(""); setDue(""); }}>
            {t("tasks.filters.reset")}
          </Button>
        )}
        <div className="ml-auto flex items-center gap-3">
          <span className="text-xs text-zinc-500">{t("tasks.count", { count: tasks.length })}</span>
          <Button variant="primary" size="sm" onClick={() => openNewTask({ project_id: projectId })}>
            <Plus size={14} /> {t("tasks.new")}
          </Button>
        </div>
      </div>

      {isLoading ? (
        <div className="flex flex-col gap-1" aria-busy>{[0, 1, 2, 3].map((i) => <div key={i} className="h-9 animate-pulse rounded-lg bg-zinc-100 dark:bg-zinc-800" />)}</div>
      ) : tasks.length === 0 ? (
        <EmptyState
          title={t("tasks.empty")}
          hint={t("tasks.emptyHint")}
          action={<Button variant="primary" onClick={() => openNewTask({ project_id: projectId })}>{t("tasks.createFirst")}</Button>}
        />
      ) : (
        <div className="flex flex-col">{tasks.map((x) => <TaskRow key={x.id} task={x} />)}</div>
      )}
    </div>
  );
}
