import { useState } from "react";
import { useMutation, useQueries, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, Plus } from "lucide-react";
import clsx from "clsx";
import { api } from "../../lib/api";
import { addDays, parseISODate, todayISO, weekStart } from "../../lib/dates";
import i18n from "../../i18n";
import { Button, Dialog, Muted, Panel, Tabs, toast, toastError } from "../../components/ui";
import { openNewTask } from "../tasks/bus";
import { TaskList, TaskRow } from "../tasks/TaskRow";
import { q } from "../../lib/queries";

const longDate = (iso: string) =>
  parseISODate(iso).toLocaleDateString(i18n.language === "en" ? "en-GB" : "fr-FR", { weekday: "long", day: "numeric", month: "long" });

export default function TodayPage() {
  const { t } = useTranslation();
  const [date, setDate] = useState(todayISO());
  const [view, setView] = useState<"day" | "week">("day");
  const [adding, setAdding] = useState(false);
  const step = view === "week" ? 7 : 1;
  const isToday = date === todayISO();

  return (
    <div className="mx-auto max-w-5xl px-6 pt-5 pb-8">
      <header className="flex flex-col gap-4">
        <div className="flex items-end gap-4">
          <div className="min-w-0 flex-1">
            <h1 className="text-xl font-medium">{t("dashboard.day.title")}</h1>
            <p className="mt-0.5 text-sm text-ink-3 first-letter:uppercase" aria-live="polite">{longDate(date)}</p>
          </div>
          <Button variant="primary" size="sm" onClick={() => openNewTask({ planned_date: date })}><Plus size={14} /> {t("tasks.new")}</Button>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-1">
            <Button variant="ghost" size="sm" aria-label={t("dashboard.day.prev")} onClick={() => setDate(addDays(date, -step))}><ChevronLeft size={16} /></Button>
            <Button variant="secondary" size="sm" disabled={isToday} onClick={() => setDate(todayISO())}>{t("dashboard.day.backToToday")}</Button>
            <Button variant="ghost" size="sm" aria-label={t("dashboard.day.next")} onClick={() => setDate(addDays(date, step))}><ChevronRight size={16} /></Button>
          </div>
          <Tabs
            variant="segmented"
            label={t("dashboard.day.title")}
            value={view}
            onChange={setView}
            items={[{ id: "day", label: t("dashboard.day.viewDay") }, { id: "week", label: t("dashboard.day.viewWeek") }]}
          />
          <Button variant="ghost" size="sm" className="ml-auto" onClick={() => setAdding(true)}>{t("dashboard.day.addExisting")}</Button>
        </div>
      </header>
      {view === "day" ? <DayView date={date} /> : <WeekView date={date} onPick={(d) => { setDate(d); setView("day"); }} />}
      <AddToDayDialog date={date} open={adding} onClose={() => setAdding(false)} />
    </div>
  );
}

function DayView({ date }: { date: string }) {
  const { t } = useTranslation();
  const { data } = useQuery(q.tasks.myDay(date));
  const empty = data && !data.today.length && !data.overdue.length;
  return (
    <div className="mt-6 flex flex-col gap-4">
      <Panel list title={t("dashboard.day.planned")} count={data?.today.length}>
        <TaskList tasks={data?.today ?? []} empty={t("dashboard.day.empty")} showProject />
      </Panel>
      {!empty && (data?.overdue.length ?? 0) > 0 && (
        <Panel list title={t("dashboard.day.overdue")} count={data?.overdue.length}>
          <TaskList tasks={data?.overdue ?? []} empty="" showProject />
        </Panel>
      )}
    </div>
  );
}

function WeekView({ date, onPick }: { date: string; onPick: (d: string) => void }) {
  const { t } = useTranslation();
  const start = weekStart(date);
  const days = Array.from({ length: 7 }, (_, i) => addDays(start, i));
  const results = useQueries({ queries: days.map((d) => q.tasks.myDay(d)) });
  return (
    <div className="mt-6 grid gap-4 md:grid-cols-2 xl:grid-cols-4">
      {days.map((d, i) => {
        const tasks = results[i].data?.today ?? [];
        return (
          <section
            key={d}
            aria-label={longDate(d)}
            className={clsx("rounded-xl border bg-surface p-2", d === todayISO() ? "border-accent" : "border-line")}
          >
            <button type="button" onClick={() => onPick(d)} className="mb-1 flex h-8 w-full items-center justify-between px-2 text-left text-sm font-medium first-letter:uppercase hover:text-accent">
              <span>{longDate(d)}</span>
              <span className="font-mono text-xs font-normal text-ink-3 tabular-nums">{t("dashboard.day.taskCount", { count: tasks.length })}</span>
            </button>
            {tasks.length ? tasks.map((x) => <TaskRow key={x.id} task={x} />) : <Muted>{t("dashboard.day.weekEmpty")}</Muted>}
          </section>
        );
      })}
    </div>
  );
}

/** « Ajouter a aujourd'hui » : fixe planned_date = jour affiche sur une tache existante. */
function AddToDayDialog({ date, open, onClose }: { date: string; open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const { data = [] } = useQuery({ ...q.tasks.list({ sort: "priority", limit: 200 }), enabled: open });
  const add = useMutation({
    mutationFn: (id: string) => api.tasks.update(id, { planned_date: date }),
    onSuccess: () => toast("success", t("dashboard.day.added")),
    onError: toastError,
  });
  const items = data.filter((x) => x.planned_date !== date && x.status !== "proposed");
  return (
    <Dialog open={open} onClose={onClose} title={t("dashboard.day.addTitle")}>
      <div className="flex max-h-[55vh] flex-col overflow-y-auto">
        {items.length === 0 && <Muted>{t("dashboard.day.addEmpty")}</Muted>}
        {items.map((x) => (
          <div key={x.id} className="flex items-center gap-2 rounded-lg px-2 py-1.5 hover:bg-hover">
            <span className="min-w-0 flex-1 truncate">{x.title}</span>
            <span className="shrink-0 text-xs text-ink-3">{x.project_name}</span>
            <Button size="sm" onClick={() => add.mutate(x.id)}>{t("dashboard.day.add")}</Button>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
