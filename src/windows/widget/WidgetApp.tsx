import { useEffect, useRef, useState } from "react";
import type { MouseEvent as ReactMouseEvent, ReactNode } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  AppWindow, Check, ChevronDown, CircleAlert, EyeOff, Loader, LocateFixed, MicOff, MoreHorizontal, PenLine, Square, X,
} from "lucide-react";
import clsx from "clsx";
import { api, captureApi, type NoteSummary, type Project } from "../../lib/api";
import { EVT, useInvalidateOnDataChanged, useTauriEvent, type NoteStatusEvent, type ToastEvent } from "../../lib/events";
import { useAppearance, useSetting } from "../../lib/theme";
import { formatClock, useRecording } from "./useRecording";

const LANGS = ["auto", "fr", "mg", "en"] as const;
const CANCEL_CONFIRM_MS = 10_000;

/** Glisser la fenetre depuis un bouton sans perdre le clic : demarre apres 4 px de deplacement. */
function useDragFromButton() {
  const origin = useRef<{ x: number; y: number } | null>(null);
  const dragged = useRef(false);
  return {
    consumeDrag: () => {
      const d = dragged.current;
      dragged.current = false;
      return d;
    },
    handlers: {
      onMouseDown: (e: ReactMouseEvent) => {
        dragged.current = false;
        if (e.button === 0) origin.current = { x: e.clientX, y: e.clientY };
      },
      onMouseMove: (e: ReactMouseEvent) => {
        const o = origin.current;
        if (o && e.buttons === 1 && Math.hypot(e.clientX - o.x, e.clientY - o.y) > 4) {
          origin.current = null;
          dragged.current = true;
          getCurrentWindow().startDragging().catch(() => {});
        }
      },
      onMouseUp: () => {
        origin.current = null;
      },
    },
  };
}

function IconButton({ label, onClick, children, className }: { label: string; onClick: () => void; children: ReactNode; className?: string }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className={clsx("grid size-7 place-items-center rounded-md text-zinc-500 hover:bg-zinc-200/70 dark:text-zinc-400 dark:hover:bg-zinc-700/70", className)}
    >
      {children}
    </button>
  );
}

function aiIcon(status: string) {
  if (status === "analyzed") return <Check className="size-3.5 text-emerald-600 dark:text-emerald-400" aria-hidden />;
  if (status.startsWith("error")) return <CircleAlert className="size-3.5 text-amber-600 dark:text-amber-400" aria-hidden />;
  if (status === "transcribing" || status === "analyzing") return <Loader className="size-3.5 animate-spin text-indigo-600 dark:text-indigo-400" aria-hidden />;
  return <span aria-hidden className="mx-1 size-1.5 rounded-full bg-zinc-400" />;
}

export function WidgetApp() {
  const { t } = useTranslation();
  useAppearance();
  useInvalidateOnDataChanged();
  const qc = useQueryClient();
  const rec = useRecording();
  const recording = rec.state === "recording";

  const pref = useSetting<boolean>("widget.expanded", false);
  const autoExpand = useSetting<boolean>("capture.auto_expand_widget", true);
  const savedOpacity = useSetting<number>("widget.opacity", 1);
  const selectedId = useSetting<string>("widget.selected_project_id", "");
  const lang = useSetting<string>("capture.forced_language", "auto");
  const hotkey = useSetting<string>("hotkey.voice_toggle", "Ctrl+Alt+N");

  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [chip, setChip] = useState<{ noteId: string; projectId: string } | null>(null);
  const [changing, setChanging] = useState(false);
  const [flash, setFlash] = useState<{ kind: ToastEvent["kind"]; message: string } | null>(null);
  const [opacity, setOpacity] = useState(savedOpacity);
  const [cancelArmed, setCancelArmed] = useState(false);
  const lastDest = useRef("");
  const drag = useDragFromButton();

  const expanded = pref || menu !== null || (autoExpand && (recording || chip !== null));
  useEffect(() => {
    captureApi.widget.setExpanded(expanded).catch(() => {});
  }, [expanded]);
  useEffect(() => setOpacity(savedOpacity), [savedOpacity]);

  // Position memorisee par moniteur (F-WID-02), apres 500 ms sans mouvement.
  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    let timer: number | undefined;
    getCurrentWindow()
      .onMoved(() => {
        window.clearTimeout(timer);
        timer = window.setTimeout(() => captureApi.widget.savePosition().catch(() => {}), 500);
      })
      .then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
      window.clearTimeout(timer);
    };
  }, []);

  const { data: projects = [] } = useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });
  const { data: notes = [] } = useQuery({ queryKey: ["notes", "widget"], queryFn: () => api.notes.list({ limit: 3 }) });
  const { data: day } = useQuery({ queryKey: ["tasks", "widget-day"], queryFn: () => api.tasks.myDay() });
  const nextTasks = [...(day?.overdue ?? []), ...(day?.today ?? [])].filter((x) => x.status !== "done" && x.status !== "cancelled").slice(0, 3);

  const favorites = projects.filter((p) => p.is_favorite).slice(0, 9);
  const others = projects.filter((p) => !favorites.includes(p));
  const destId = recording ? (rec.project_id ?? "") : (projects.find((p) => p.id === selectedId)?.id ?? projects.find((p) => p.is_default)?.id ?? "");
  const project = (id: string): Project | undefined => projects.find((p) => p.id === id);
  if (recording && rec.project_id) lastDest.current = rec.project_id;

  const say = (kind: ToastEvent["kind"], message: string) => setFlash({ kind, message });
  useEffect(() => {
    if (!flash) return;
    const id = window.setTimeout(() => setFlash(null), 4000);
    return () => window.clearTimeout(id);
  }, [flash]);
  useEffect(() => {
    if (!chip || changing) return;
    const id = window.setTimeout(() => setChip(null), 8000);
    return () => window.clearTimeout(id);
  }, [chip, changing]);
  useEffect(() => {
    if (recording) setChip(null);
    setCancelArmed(false);
  }, [recording]);

  useTauriEvent<NoteStatusEvent>(EVT.noteStatus, (e) => {
    qc.invalidateQueries({ queryKey: ["notes"] });
    if (e.status === "saved") setChip({ noteId: e.note_id, projectId: lastDest.current });
  });
  useTauriEvent<ToastEvent>(EVT.toast, (e) => {
    if (e.kind !== "success") setFlash({ kind: e.kind, message: e.message });
  });

  const run = async (fn: () => Promise<unknown>) => {
    try {
      await fn();
    } catch (e) {
      say("error", String(e));
    }
  };
  const toggleRecording = () => run(() => (recording ? captureApi.stop() : captureApi.start()));
  const chooseProject = (id: string) =>
    run(() => (recording ? captureApi.setProject(id) : api.settings.set("widget.selected_project_id", id)));
  const setPref = (v: boolean) => run(() => api.settings.set("widget.expanded", v));
  const cancel = () => {
    if (rec.elapsed_ms > CANCEL_CONFIRM_MS && !cancelArmed) {
      setCancelArmed(true);
      window.setTimeout(() => setCancelArmed(false), 3000);
    } else run(() => captureApi.cancel());
  };
  const openMenu = (e: ReactMouseEvent) => {
    e.preventDefault();
    setMenu({ x: Math.max(4, Math.min(e.clientX, 130)), y: Math.max(4, Math.min(e.clientY, 220)) });
  };

  const warn = recording && rec.warning_near_max;
  const recLabel = `${t("widget.rec")} ${formatClock(rec.elapsed_ms)}`;

  if (!expanded) {
    return (
      <div className="size-full p-0.5" style={{ opacity }} onContextMenu={openMenu}>
        <button
          type="button"
          {...drag.handlers}
          onClick={() => {
            if (drag.consumeDrag()) return;
            if (recording) void toggleRecording();
            else void setPref(true);
          }}
          aria-label={recording ? `${t("widget.stop")} (${recLabel})` : t("widget.expand")}
          title={recording ? recLabel : t("widget.expand")}
          className={clsx(
            "grid size-full place-items-center rounded-full shadow-md ring-1 ring-black/10",
            recording ? "bg-red-600 text-white" : "bg-white text-zinc-500 dark:bg-zinc-800 dark:text-zinc-400 dark:ring-white/10",
          )}
        >
          {recording ? (
            <span className="flex flex-col items-center leading-none">
              <span aria-hidden className="mb-0.5 size-1.5 animate-pulse rounded-full bg-white" />
              <span className="text-[10px] font-bold tracking-wide">{t("widget.rec")}</span>
            </span>
          ) : (
            <MicOff className="size-5" aria-hidden />
          )}
        </button>
      </div>
    );
  }

  return (
    <div className="size-full p-1" style={{ opacity }} onContextMenu={openMenu}>
      <div className="relative flex h-full flex-col overflow-hidden rounded-2xl border border-zinc-200 bg-zinc-50 text-zinc-900 shadow-lg dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100">
        <div data-tauri-drag-region className="flex h-9 shrink-0 items-center justify-between pr-1.5 pl-3">
          <span className="pointer-events-none text-xs font-semibold text-zinc-500 dark:text-zinc-400">ai-note</span>
          <div className="flex">
            <IconButton label={t("widget.menu")} onClick={() => setMenu({ x: 130, y: 36 })}>
              <MoreHorizontal className="size-4" aria-hidden />
            </IconButton>
            <IconButton label={t("widget.collapse")} onClick={() => void setPref(false)}>
              <ChevronDown className="size-4" aria-hidden />
            </IconButton>
          </div>
        </div>

        <div className="flex flex-col gap-2.5 px-3 pb-3">
          {/* Bouton d'enregistrement */}
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => void toggleRecording()}
              aria-label={recording ? `${t("widget.stop")} (${recLabel})` : t("widget.record")}
              className={clsx(
                "flex h-[76px] min-w-0 flex-1 flex-col justify-center gap-1.5 rounded-xl px-3 text-left transition-colors",
                recording
                  ? clsx("bg-red-600 text-white hover:bg-red-500", warn && "animate-pulse")
                  : "bg-zinc-200/70 text-zinc-700 hover:bg-zinc-200 dark:bg-zinc-800 dark:text-zinc-200 dark:hover:bg-zinc-700/80",
              )}
            >
              {recording ? (
                <>
                  <span className="flex items-center gap-2">
                    <span aria-hidden className="size-2.5 animate-pulse rounded-full bg-white" />
                    <span className="text-sm font-bold tracking-wider">{t("widget.rec")}</span>
                    <span className="ml-auto text-2xl leading-none font-semibold tabular-nums">{formatClock(rec.elapsed_ms)}</span>
                  </span>
                  <span aria-hidden className="h-1.5 overflow-hidden rounded-full bg-white/25">
                    <span className="block h-full rounded-full bg-white transition-[width] duration-100" style={{ width: `${Math.round(rec.level * 100)}%` }} />
                  </span>
                  <span className="flex items-center gap-1.5 truncate text-xs text-white/90">
                    <Square className="size-3 shrink-0 fill-current" aria-hidden />
                    {warn ? t("widget.nearMax") : (project(destId)?.name ?? t("widget.stop"))}
                  </span>
                </>
              ) : (
                <span className="flex items-center gap-3">
                  <MicOff className="size-7 shrink-0 text-zinc-500 dark:text-zinc-400" aria-hidden />
                  <span className="min-w-0">
                    <span className="block text-sm font-semibold">{t("widget.record")}</span>
                    <span className="block truncate text-xs text-zinc-500 dark:text-zinc-400">{t("widget.micIdle")} · {hotkey}</span>
                  </span>
                </span>
              )}
            </button>
            {recording && (
              <button
                type="button"
                onClick={cancel}
                aria-label={cancelArmed ? t("widget.cancelConfirm") : t("widget.cancel")}
                title={cancelArmed ? t("widget.cancelConfirm") : t("widget.cancel")}
                className={clsx(
                  "grid w-10 shrink-0 place-items-center rounded-xl border text-xs font-medium",
                  cancelArmed ? "border-red-600 bg-red-50 text-red-700 dark:bg-red-950 dark:text-red-300" : "border-zinc-300 text-zinc-600 hover:bg-zinc-100 dark:border-zinc-600 dark:text-zinc-300 dark:hover:bg-zinc-800",
                )}
              >
                {cancelArmed ? <Check className="size-4" aria-hidden /> : <X className="size-4" aria-hidden />}
              </button>
            )}
          </div>

          {chip && !recording && (
            <div role="status" className="flex items-center gap-2 rounded-lg bg-emerald-50 px-2.5 py-1.5 text-xs text-emerald-900 dark:bg-emerald-950/60 dark:text-emerald-200">
              <Check className="size-3.5 shrink-0" aria-hidden />
              {changing ? (
                <select
                  autoFocus
                  aria-label={t("widget.changeProject")}
                  defaultValue={chip.projectId}
                  onBlur={() => setChanging(false)}
                  onChange={(e) => {
                    const id = e.target.value;
                    void run(async () => {
                      await api.notes.move(chip.noteId, id);
                      setChip({ noteId: chip.noteId, projectId: id });
                    });
                    setChanging(false);
                  }}
                  className="min-w-0 flex-1 rounded border border-emerald-300 bg-white px-1 py-0.5 text-zinc-900 dark:bg-zinc-900 dark:text-zinc-100"
                >
                  {projects.map((p) => (
                    <option key={p.id} value={p.id}>{p.name}</option>
                  ))}
                </select>
              ) : (
                <>
                  <span className="min-w-0 flex-1 truncate">{t("widget.savedIn", { project: project(chip.projectId)?.name ?? "" })}</span>
                  <button type="button" onClick={() => setChanging(true)} className="shrink-0 font-medium underline">
                    {t("widget.changeProject")}
                  </button>
                </>
              )}
            </div>
          )}

          {/* Destination toujours visible (F-CAP-05) */}
          <label className="flex flex-col gap-1">
            <span className="text-[11px] font-medium text-zinc-500 dark:text-zinc-400">{t("widget.destination")}</span>
            <select
              value={destId}
              onChange={(e) => void chooseProject(e.target.value)}
              className="w-full rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-800"
            >
              {favorites.length > 0 && (
                <optgroup label={t("widget.favorites")}>
                  {favorites.map((p, i) => (
                    <option key={p.id} value={p.id}>{i + 1} · {p.name}</option>
                  ))}
                </optgroup>
              )}
              <optgroup label={favorites.length > 0 ? t("widget.otherProjects") : t("widget.projects")}>
                {others.map((p) => (
                  <option key={p.id} value={p.id}>{p.name}</option>
                ))}
              </optgroup>
            </select>
          </label>

          <div role="radiogroup" aria-label={t("widget.language")} className="flex gap-1 rounded-lg bg-zinc-200/60 p-0.5 dark:bg-zinc-800">
            {LANGS.map((l) => (
              <button
                key={l}
                type="button"
                role="radio"
                aria-checked={lang === l}
                onClick={() => void run(() => api.settings.set("capture.forced_language", l))}
                className={clsx(
                  "h-6 flex-1 rounded-md text-xs font-medium",
                  lang === l ? "bg-white text-indigo-700 shadow-sm dark:bg-zinc-700 dark:text-indigo-300" : "text-zinc-500 hover:text-zinc-800 dark:text-zinc-400 dark:hover:text-zinc-200",
                )}
              >
                {l === "auto" ? t("widget.langAuto") : l.toUpperCase()}
              </button>
            ))}
          </div>

          <div className="flex gap-2">
            <button type="button" onClick={() => void captureApi.openQuickNote()} className="flex h-8 flex-1 items-center justify-center gap-1.5 rounded-lg border border-zinc-300 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800">
              <PenLine className="size-3.5" aria-hidden />
              {t("widget.textNote")}
            </button>
            <button type="button" onClick={() => void captureApi.openMain()} className="flex h-8 flex-1 items-center justify-center gap-1.5 rounded-lg border border-zinc-300 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800">
              <AppWindow className="size-3.5" aria-hidden />
              {t("widget.openApp")}
            </button>
          </div>

          {/* Etat IA des dernieres notes (F-WID-05) */}
          <section aria-label={t("widget.aiStatus")} className="flex flex-col gap-1">
            <h2 className="text-[11px] font-medium text-zinc-500 dark:text-zinc-400">{t("widget.aiStatus")}</h2>
            {notes.length === 0 && <p className="text-xs text-zinc-400">{t("widget.noNotes")}</p>}
            {notes.slice(0, 2).map((n: NoteSummary) => (
              <p key={n.id} className="flex items-center gap-1.5 text-xs">
                {aiIcon(n.status)}
                <span className="min-w-0 flex-1 truncate">{n.title || t("widget.untitled")}</span>
                <span className="shrink-0 text-zinc-500 dark:text-zinc-400">{t(`widget.status.${n.status}`)}</span>
              </p>
            ))}
          </section>

          {/* Prochaines taches du jour (F-WID-06) */}
          <section aria-label={t("widget.nextTasks")} className="flex flex-col gap-1">
            <h2 className="text-[11px] font-medium text-zinc-500 dark:text-zinc-400">{t("widget.nextTasks")}</h2>
            {nextTasks.length === 0 && <p className="text-xs text-zinc-400">{t("widget.noTasks")}</p>}
            {nextTasks.map((task) => (
              <p key={task.id} className="flex items-center gap-1.5 text-xs">
                <span aria-hidden className="size-2 shrink-0 rounded-full" style={{ background: task.project_color }} />
                <span className="truncate">{task.title}</span>
              </p>
            ))}
          </section>

          {flash && (
            <p role="status" className={clsx("rounded-lg px-2.5 py-1.5 text-xs", flash.kind === "error" ? "bg-amber-50 text-amber-900 dark:bg-amber-950/60 dark:text-amber-200" : "bg-zinc-200/70 dark:bg-zinc-800")}>
              {flash.message}
            </p>
          )}
        </div>

        {menu && (
          <>
            <div className="fixed inset-0 z-10" onMouseDown={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }} />
            <div
              role="menu"
              aria-label={t("widget.menu")}
              style={{ left: menu.x, top: menu.y }}
              className="absolute z-20 w-44 rounded-lg border border-zinc-200 bg-white p-1 text-xs shadow-lg dark:border-zinc-700 dark:bg-zinc-800"
            >
              <MenuItem icon={<EyeOff className="size-3.5" />} label={t("widget.hide")} onClick={() => { setMenu(null); void captureApi.widget.hide(); }} />
              <MenuItem icon={<LocateFixed className="size-3.5" />} label={t("widget.resetPosition")} onClick={() => { setMenu(null); void captureApi.widget.resetPosition(); }} />
              <MenuItem icon={<AppWindow className="size-3.5" />} label={t("widget.openApp")} onClick={() => { setMenu(null); void captureApi.openMain(); }} />
              <label className="flex flex-col gap-1 px-2 py-1.5">
                <span>{t("widget.opacity")} · {Math.round(opacity * 100)}%</span>
                <input
                  type="range"
                  min={0.3}
                  max={1}
                  step={0.05}
                  value={opacity}
                  onChange={(e) => setOpacity(Number(e.target.value))}
                  onMouseUp={() => void run(() => api.settings.set("widget.opacity", opacity))}
                  onKeyUp={() => void run(() => api.settings.set("widget.opacity", opacity))}
                  className="accent-indigo-600"
                />
              </label>
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function MenuItem({ icon, label, onClick }: { icon: ReactNode; label: string; onClick: () => void }) {
  return (
    <button type="button" role="menuitem" onClick={onClick} className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left hover:bg-zinc-100 dark:hover:bg-zinc-700">
      {icon}
      {label}
    </button>
  );
}
