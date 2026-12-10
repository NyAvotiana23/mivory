import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import clsx from "clsx";
import { addDays, formatDayShort, todayISO, weekStart } from "../../lib/dates";
import { q } from "../../lib/queries";
import { Panel, Muted } from "../../components/ui";

const WEEKS = 8; // le backend renvoie les 56 derniers jours

/** Liste classee avec barres fines : label, barre proportionnelle au max, valeur. */
export function Bars({ rows, empty }: { rows: { key: string; label: string; value: number; shown: string; color?: string }[]; empty: string }) {
  const max = Math.max(1, ...rows.map((r) => r.value));
  if (!rows.length) return <Muted>{empty}</Muted>;
  return (
    <ul className="flex flex-col gap-2 py-1">
      {rows.map((r) => (
        <li key={r.key} className="grid grid-cols-[minmax(0,7rem)_1fr_3.5rem] items-center gap-3 text-xs">
          <span className="flex min-w-0 items-center gap-1.5 text-ink-2" title={r.label}>
            {r.color && <span aria-hidden className="size-2 shrink-0 rounded-full" style={{ backgroundColor: r.color }} />}
            <span className="truncate">{r.label}</span>
          </span>
          <span className="h-1 overflow-hidden rounded-full bg-hover">
            <span className="block h-full rounded-full bg-ink-3" style={{ width: `${(r.value / max) * 100}%` }} />
          </span>
          <span className="text-right font-mono text-ink-2 tabular-nums">{r.shown}</span>
        </li>
      ))}
    </ul>
  );
}

/** Graphique principal : taches terminees par semaine, la semaine en cours a l'accent. */
function WeekChart({ counts }: { counts: Map<string, number> }) {
  const { t } = useTranslation();
  const current = weekStart(todayISO());
  const weeks = Array.from({ length: WEEKS }, (_, i) => addDays(current, (i - WEEKS + 1) * 7));
  const values = weeks.map((w) => counts.get(w) ?? 0);
  const max = Math.max(1, ...values);
  const total = values.reduce((a, b) => a + b, 0);
  const last = values[WEEKS - 1];
  const prev = values[WEEKS - 2];
  return (
    <div className="flex flex-col gap-4 pt-1">
      <p className="flex items-baseline gap-3">
        <span className="font-mono text-3xl text-ink tabular-nums">{last}</span>
        <span className="text-xs text-ink-3">{t("dashboard.stats.vsLastWeek", { diff: last - prev >= 0 ? `+${last - prev}` : String(last - prev) })}</span>
        <span className="ml-auto text-xs text-ink-3">{t("dashboard.stats.total", { n: total, weeks: WEEKS })}</span>
      </p>
      <ol className="grid h-36 grid-cols-8 items-end gap-2 border-b border-line">
        {weeks.map((w, i) => (
          <li
            key={w}
            className="flex h-full flex-col justify-end"
            title={`${t("dashboard.stats.weekOf", { date: formatDayShort(w) })} : ${values[i]}`}
          >
            <span
              className={clsx("block min-h-0.5 rounded-t-sm", i === WEEKS - 1 ? "bg-accent" : "bg-line-strong")}
              style={{ height: `${(values[i] / max) * 100}%` }}
            />
          </li>
        ))}
      </ol>
      <ol aria-hidden className="-mt-2 grid grid-cols-8 gap-2 font-mono text-[11px] text-ink-3">
        {weeks.map((w) => <li key={w} className="truncate text-center">{formatDayShort(w)}</li>)}
      </ol>
    </div>
  );
}

export function StatsPanel({ projectId }: { projectId?: string }) {
  const { t } = useTranslation();
  const { data } = useQuery(q.dashboard.stats(projectId));
  const empty = t("dashboard.stats.empty");
  const counts = new Map((data?.done_per_week ?? []).map((w) => [w.week, w.count]));
  return (
    <section aria-label={t("dashboard.stats.title")} className="grid gap-4 lg:grid-cols-3">
      <Panel title={t("dashboard.stats.donePerWeek")} className="lg:col-span-2">
        <WeekChart counts={counts} />
      </Panel>
      <div className="flex flex-col gap-4">
        <Panel title={t("dashboard.stats.notesPerProject")}>
          <Bars
            empty={empty}
            rows={(data?.notes_per_project ?? []).filter((p) => p.count > 0).map((p) => ({ key: p.project_id, label: p.name, value: p.count, shown: String(p.count), color: p.color }))}
          />
        </Panel>
        <Panel title={t("dashboard.stats.audioPerLanguage")}>
          <Bars
            empty={empty}
            rows={(data?.audio_minutes_per_language ?? []).map((l) => ({
              key: l.language,
              label: t(`notes.lang.${l.language}`, { defaultValue: l.language }),
              value: l.minutes,
              shown: t("dashboard.stats.minutes", { n: Math.round(l.minutes) }),
            }))}
          />
        </Panel>
      </div>
    </section>
  );
}
