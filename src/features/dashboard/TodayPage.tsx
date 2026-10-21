import { useState } from "react";
import { useMutation, useQueries, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ChevronLeft, ChevronRight, Plus } from "lucide-react";
import clsx from "clsx";
import { api } from "../../lib/api";
import { addDays, parseISODate, todayISO } from "../../lib/dates";
import i18n from "../../i18n";
import { Button, Dialog, Tabs, toast } from "../../components/ui";
import { openNewTask } from "../tasks/bus";
import { TaskRow } from "../tasks/TaskRow";
import { Block, Muted, TaskList } from "./DashboardView";

/** Lundi de la semaine contenant `iso`. */
export function weekStart(iso: string): string {
  const dow = (parseISODate(iso).getDay() + 6) % 7;
  return addDays(iso, -dow);
}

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
      <header className="flex flex-wrap items-center gap-3">
        <h1 className="text-xl font-semibold">{t("dashboard.day.title")}</h1>
        <div className="flex items-center gap-1">
          <Button variant="ghost" size="sm" aria-label={t("dashboard.day.prev")} onClick={() => setDate(addDays(date, -step))}><ChevronLeft size={16} /></Button>
          <Button variant="secondary" size="sm" disabled={isToday} onClick={() => setDate(todayISO())}>{t("dashboard.day.backToToday")}</Button>
          <Button variant="ghost" size="sm" aria-label={t("dashboard.day.next")} onClick={() => setDate(addDays(date, step))}><ChevronRight size={16} /></Button>
        </div>
        <span className="text-sm font-medium capitalize text-zinc-600 dark:text-zinc-400" aria-live="polite">{longDate(date)}</span>
        <div className="ml-auto flex items-center gap-2">
          <div className="w-44">
            <Tabs
              label={t("dashboard.day.title")}
              value={view}
              onChange={setView}
              items={[{ id: "day", label: t("dashboard.day.viewDay") }, { id: "week", label: t("dashboard.day.viewWeek") }]}
            />
          </div>
          <Button size="sm" onClick={() => setAdding(true)}>{t("dashboard.day.addExisting")}</Button>
          <Button variant="primary" size="sm" onClick={() => openNewTask({ planned_date: date })}><Plus size={14} /> {t("tasks.new")}</Button>
        </div>
      </header>
      {view === "day" ? <DayView date={date} /> : <WeekView date={date} onPick={(d) => { setDate(d); setView("day"); }} />}
      <AddToDayDialog date={date} open={adding} onClose={() => setAdding(false)} />
    </div>
  );
}

function DayView({ date }: { date: string }) {
  const { t } = useTranslation();
  const { data } = useQuery({ queryKey: ["tasks", "myday", date], queryFn: () => api.tasks.myDay(date) });
  const empty = data && !data.today.length && !data.overdue.length;
  return (
    <div className="mt-4 flex flex-col gap-4">
      <Block title={t("dashboard.day.planned")} count={data?.today.length}>
        <TaskList tasks={data?.today ?? []} empty={t("dashboard.day.empty")} showProject />
      </Block>
      {!empty && (data?.overdue.length ?? 0) > 0 && (
        <Block title={t("dashboard.day.overdue")} count={data?.overdue.length}>
          <TaskList tasks={data?.overdue ?? []} empty="" showProject />
        </Block>
      )}
    </div>
  );
}

function WeekView({ date, onPick }: { date: string; onPick: (d: string) => void }) {
  const { t } = useTranslation();
  const start = weekStart(date);
  const days = Array.from({ length: 7 }, (_, i) => addDays(start, i));
  const results = useQueries({ queries: days.map((d) => ({ queryKey: ["tasks", "myday", d], queryFn: () => api.tasks.myDay(d) })) });
  return (
    <div className="mt-4 grid gap-3 md:grid-cols-2 xl:grid-cols-4">
      {days.map((d, i) => {
        const tasks = results[i].data?.today ?? [];
        return (
          <section
            key={d}
            aria-label={longDate(d)}
            className={clsx("rounded-xl border bg-white p-2 dark:bg-zinc-900", d === todayISO() ? "border-indigo-400 dark:border-indigo-500" : "border-zinc-200 dark:border-zinc-800")}
          >
            <button type="button" onClick={() => onPick(d)} className="mb-1 flex w-full items-baseline justify-between px-2 text-left text-sm font-semibold capitalize hover:text-indigo-600">
              <span>{longDate(d)}</span>
              <span className="text-xs font-normal text-zinc-500">{t("dashboard.day.taskCount", { count: tasks.length })}</span>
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
  const { data = [] } = useQuery({ queryKey: ["tasks", "list", "addable"], queryFn: () => api.tasks.list({ sort: "priority", limit: 200 }), enabled: open });
  const add = useMutation({
    mutationFn: (id: string) => api.tasks.update(id, { planned_date: date }),
    onSuccess: () => toast("success", t("dashboard.day.added")),
    onError: (e) => toast("error", String(e)),
  });
  const items = data.filter((x) => x.planned_date !== date && x.status !== "proposed");
  return (
    <Dialog open={open} onClose={onClose} title={t("dashboard.day.addTitle")}>
      <div className="flex max-h-[55vh] flex-col overflow-y-auto">
        {items.length === 0 && <Muted>{t("dashboard.day.addEmpty")}</Muted>}
        {items.map((x) => (
          <div key={x.id} className="flex items-center gap-2 rounded-lg px-2 py-1.5 hover:bg-zinc-100 dark:hover:bg-zinc-800/60">
            <span className="min-w-0 flex-1 truncate">{x.title}</span>
            <span className="shrink-0 text-xs text-zinc-500">{x.project_name}</span>
            <Button size="sm" onClick={() => add.mutate(x.id)}>{t("dashboard.day.add")}</Button>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
