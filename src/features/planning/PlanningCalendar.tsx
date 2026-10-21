import "./calendar.css";
import { useMemo, useRef, useState } from "react";
import { useQueries } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import FullCalendar from "@fullcalendar/react";
import dayGridPlugin from "@fullcalendar/daygrid";
import timeGridPlugin from "@fullcalendar/timegrid";
import listPlugin from "@fullcalendar/list";
import interactionPlugin from "@fullcalendar/interaction";
import frLocale from "@fullcalendar/core/locales/fr";
import type { DatesSetArg, EventClickArg, EventDropArg } from "@fullcalendar/core";
import { ChevronLeft, ChevronRight, Mic } from "lucide-react";
import { api, type Task } from "../../lib/api";
import { addDays, formatDate, parseISODate, toISODate, todayISO } from "../../lib/dates";
import i18n from "../../i18n";
import { Button, Checkbox, EmptyState, ProjectDot, Tabs, toast } from "../../components/ui";
import { openTask } from "../tasks/bus";
import { useProjects } from "../tasks/hooks";
import { buildEvents, type Layers } from "./events";

type Mode = "calendar" | "timeline";
const DEFAULT_LAYERS: Layers = { notes: true, due: true, planned: true, done: false };

function monthRange(anchor: string) {
  const d = parseISODate(anchor);
  return { from: toISODate(new Date(d.getFullYear(), d.getMonth(), 1)), to: toISODate(new Date(d.getFullYear(), d.getMonth() + 1, 0)) };
}

/** Planning d'un projet (projectId) ou global (sans). Calendrier FullCalendar + chronologie. */
export default function PlanningCalendar({ projectId }: { projectId?: string }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { data: projects = [] } = useProjects();
  const calRef = useRef<FullCalendar>(null);
  const [mode, setMode] = useState<Mode>("calendar");
  const [layers, setLayers] = useState<Layers>(DEFAULT_LAYERS);
  const [calRange, setCalRange] = useState(() => monthRange(todayISO()));
  const [anchor, setAnchor] = useState(todayISO());
  const range = mode === "calendar" ? calRange : monthRange(anchor);

  // Notes +/- 1 jour : le filtre serveur compare des dates UTC, l'affichage est local.
  const notesFrom = addDays(range.from, -1);
  const notesTo = addDays(range.to, 1);
  const [notesQ, plannedQ, dueQ, doneQ] = useQueries({
    queries: [
      { queryKey: ["notes", "planning", projectId, notesFrom, notesTo], queryFn: () => api.notes.list({ project_id: projectId, from: notesFrom, to: notesTo, limit: 2000 }) },
      { queryKey: ["tasks", "planning", "planned", projectId, range.from, range.to], queryFn: () => api.tasks.list({ project_id: projectId, planned_from: range.from, planned_to: range.to }) },
      { queryKey: ["tasks", "planning", "due", projectId, range.from, range.to], queryFn: () => api.tasks.list({ project_id: projectId, due_from: range.from, due_to: range.to }) },
      // ponytail: pas de filtre SQL sur completed_at ; plafonne aux 500 derniers termines, a affiner si besoin.
      { queryKey: ["tasks", "planning", "done", projectId], queryFn: () => api.tasks.list({ project_id: projectId, status: ["done"], include_done: true, limit: 500 }), enabled: layers.done },
    ],
  });

  const events = useMemo(() => {
    const byId = new Map<string, Task>();
    [...(plannedQ.data ?? []), ...(dueQ.data ?? []), ...(doneQ.data ?? [])].forEach((x) => byId.set(x.id, x));
    const colors = new Map(projects.map((p) => [p.id, p.color]));
    const names = new Map(projects.map((p) => [p.id, p.name]));
    return buildEvents({
      notes: notesQ.data ?? [],
      tasks: [...byId.values()],
      layers,
      range,
      colorOf: (id) => colors.get(id),
      nameOf: (id) => names.get(id),
      dueLabel: (title) => t("planning.eventDue", { title }),
      untitled: t("notes.untitled"),
    });
  }, [notesQ.data, plannedQ.data, dueQ.data, doneQ.data, layers, range.from, range.to, projects, t]); // eslint-disable-line react-hooks/exhaustive-deps

  const onDatesSet = (a: DatesSetArg) => {
    const r = { from: toISODate(a.start), to: toISODate(new Date(a.end.getTime() - 1)) };
    setCalRange((c) => (c.from === r.from && c.to === r.to ? c : r));
  };
  const onClick = (a: EventClickArg) => {
    a.jsEvent.preventDefault();
    const { kind, refId } = a.event.extendedProps as { kind: string; refId: string };
    if (kind === "note") navigate(`/notes/${refId}`);
    else openTask(refId);
  };
  const onDrop = async (a: EventDropArg) => {
    const { refId } = a.event.extendedProps as { refId: string };
    try {
      await api.tasks.update(refId, { planned_date: toISODate(a.event.start!) });
      toast("success", t("planning.moved"));
    } catch (e) {
      a.revert();
      toast("error", String(e));
    }
  };

  const layerItems: [keyof Layers, string][] = [["notes", "notes"], ["due", "due"], ["planned", "planned"], ["done", "done"]];
  const isEn = i18n.language === "en";

  return (
    <div className="flex flex-col gap-3 py-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="w-60">
          <Tabs
            label={t("planning.title")}
            value={mode}
            onChange={setMode}
            items={[{ id: "calendar", label: t("planning.calendar") }, { id: "timeline", label: t("planning.timeline") }]}
          />
        </div>
        <fieldset className="flex flex-wrap items-center gap-x-4 gap-y-1">
          <legend className="sr-only">{t("planning.layers.label")}</legend>
          {layerItems.map(([k, key]) => (
            <Checkbox key={k} label={t(`planning.layers.${key}`)} checked={layers[k]} onChange={(e) => setLayers({ ...layers, [k]: e.target.checked })} />
          ))}
        </fieldset>
      </div>

      {mode === "calendar" ? (
        <>
          <div className="planning-cal">
            <FullCalendar
              ref={calRef}
              plugins={[dayGridPlugin, timeGridPlugin, listPlugin, interactionPlugin]}
              initialView="dayGridMonth"
              locales={[frLocale]}
              locale={isEn ? "en" : "fr"}
              firstDay={1}
              height="auto"
              nowIndicator
              headerToolbar={{ left: "prev,next today", center: "title", right: "dayGridMonth,timeGridWeek,timeGridDay,listWeek" }}
              buttonText={{
                today: t("planning.views.today"), month: t("planning.views.month"), week: t("planning.views.week"),
                day: t("planning.views.day"), list: t("planning.views.list"),
              }}
              events={events}
              editable={false}
              eventDurationEditable={false}
              eventTimeFormat={{ hour: "2-digit", minute: "2-digit", hour12: false }}
              dayMaxEvents={4}
              datesSet={onDatesSet}
              eventClick={onClick}
              eventDrop={onDrop}
              eventDidMount={(a) => a.el.setAttribute("title", a.event.title)}
            />
          </div>
          <p className="text-xs text-zinc-500">{t("planning.dragHint")}</p>
        </>
      ) : (
        <Timeline events={events} anchor={anchor} setAnchor={setAnchor} global={!projectId} />
      )}
    </div>
  );
}

function Timeline({ events, anchor, setAnchor, global }: { events: ReturnType<typeof buildEvents>; anchor: string; setAnchor: (d: string) => void; global: boolean }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const shift = (n: number) => {
    const d = parseISODate(anchor);
    setAnchor(toISODate(new Date(d.getFullYear(), d.getMonth() + n, 1)));
  };
  const month = parseISODate(anchor).toLocaleDateString(i18n.language === "en" ? "en-GB" : "fr-FR", { month: "long", year: "numeric" });
  const day = (e: { start: string; allDay: boolean }) => (e.allDay ? e.start : toISODate(new Date(e.start)));
  const sorted = [...events].sort((a, b) => (day(a) + (a.allDay ? "" : a.start)).localeCompare(day(b) + (b.allDay ? "" : b.start)));
  const days = [...new Set(sorted.map(day))];
  const time = (s: string) => new Date(s).toLocaleTimeString(i18n.language === "en" ? "en-GB" : "fr-FR", { hour: "2-digit", minute: "2-digit" });

  return (
    <div>
      <div className="mb-3 flex items-center gap-1">
        <Button variant="ghost" size="sm" aria-label={t("planning.prev")} onClick={() => shift(-1)}><ChevronLeft size={16} /></Button>
        <h2 className="min-w-40 text-center text-sm font-semibold capitalize" aria-live="polite">{month}</h2>
        <Button variant="ghost" size="sm" aria-label={t("planning.next")} onClick={() => shift(1)}><ChevronRight size={16} /></Button>
      </div>
      {days.length === 0 ? (
        <EmptyState title={t("planning.timelineEmpty")} hint={t("planning.timelineEmptyHint")} />
      ) : (
        days.map((d) => (
          <section key={d} aria-label={formatDate(d)} className="mb-4">
            <h3 className="mb-1 border-b border-zinc-200 pb-1 text-xs font-semibold tracking-wide text-zinc-500 uppercase dark:border-zinc-800">{formatDate(d)}</h3>
            {sorted.filter((e) => day(e) === d).map((e) => (
              <button
                key={e.id}
                type="button"
                onClick={() => (e.kind === "note" ? navigate(`/notes/${e.refId}`) : openTask(e.refId))}
                className="grid w-full grid-cols-[3.5rem_1fr_auto] items-start gap-3 rounded-lg px-2 py-2 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800/60"
              >
                <span className="pt-0.5 text-xs tabular-nums text-zinc-500">{e.allDay ? "—" : time(e.start)}</span>
                <span className="min-w-0">
                  <span className="flex items-center gap-2">
                    {e.kind === "note" && <Mic size={13} className="shrink-0 text-zinc-400" aria-hidden />}
                    <ProjectDot color={e.color} />
                    <span className="truncate font-medium">{e.title}</span>
                  </span>
                  {e.summary && <span className="mt-0.5 line-clamp-2 block text-zinc-500">{e.summary}</span>}
                  {global && e.projectName && <span className="text-xs text-zinc-400">{e.projectName}</span>}
                </span>
                <span className="flex items-center gap-2 text-xs text-zinc-500">
                  {e.language && <span className="uppercase">{e.language}</span>}
                  <span>{e.kind === "note" ? t("planning.typeNote") : t("planning.typeTask")}</span>
                </span>
              </button>
            ))}
          </section>
        ))
      )}
    </div>
  );
}
