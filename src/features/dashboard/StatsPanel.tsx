import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api } from "../../lib/api";
import { formatDate } from "../../lib/dates";

/** Barres horizontales CSS : label, barre proportionnelle au max, valeur. */
export function Bars({ rows, empty }: { rows: { key: string; label: string; value: number; shown: string; color?: string }[]; empty: string }) {
  const max = Math.max(1, ...rows.map((r) => r.value));
  if (!rows.length) return <p className="py-2 text-sm text-zinc-500">{empty}</p>;
  return (
    <ul className="flex flex-col gap-1.5">
      {rows.map((r) => (
        <li key={r.key} className="grid grid-cols-[8rem_1fr_3.5rem] items-center gap-2 text-xs">
          <span className="truncate text-zinc-600 dark:text-zinc-400" title={r.label}>{r.label}</span>
          <span className="h-2 overflow-hidden rounded-full bg-zinc-100 dark:bg-zinc-800">
            <span className="block h-full rounded-full bg-indigo-500" style={{ width: `${(r.value / max) * 100}%`, backgroundColor: r.color }} />
          </span>
          <span className="text-right tabular-nums">{r.shown}</span>
        </li>
      ))}
    </ul>
  );
}

export function StatsPanel({ projectId }: { projectId?: string }) {
  const { t } = useTranslation();
  const { data } = useQuery({ queryKey: ["dashboard", "stats", projectId ?? "all"], queryFn: () => api.stats(projectId) });
  const empty = t("dashboard.stats.empty");
  const card = "rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900";
  return (
    <section aria-label={t("dashboard.stats.title")} className="grid gap-4 lg:grid-cols-3">
      <div className={card}>
        <h3 className="mb-2 text-sm font-semibold">{t("dashboard.stats.donePerWeek")}</h3>
        <Bars
          empty={empty}
          rows={(data?.done_per_week ?? []).map((w) => ({
            key: w.week,
            label: t("dashboard.stats.weekOf", { date: formatDate(w.week) }),
            value: w.count,
            shown: String(w.count),
          }))}
        />
      </div>
      <div className={card}>
        <h3 className="mb-2 text-sm font-semibold">{t("dashboard.stats.notesPerProject")}</h3>
        <Bars
          empty={empty}
          rows={(data?.notes_per_project ?? []).filter((p) => p.count > 0).map((p) => ({ key: p.project_id, label: p.name, value: p.count, shown: String(p.count), color: p.color }))}
        />
      </div>
      <div className={card}>
        <h3 className="mb-2 text-sm font-semibold">{t("dashboard.stats.audioPerLanguage")}</h3>
        <Bars
          empty={empty}
          rows={(data?.audio_minutes_per_language ?? []).map((l) => ({
            key: l.language,
            label: t(`notes.lang.${l.language}`, { defaultValue: l.language }),
            value: l.minutes,
            shown: t("dashboard.stats.minutes", { n: Math.round(l.minutes) }),
          }))}
        />
      </div>
    </section>
  );
}
