// Bibliotheque audio (F-AUD-03/05/06) : liste filtrable, lecture, espace disque, integrite, export dataset.
import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { BadgeCheck, Headphones, Pause, Play, ShieldCheck, Upload } from "lucide-react";
import { api } from "../../lib/api";
import type { AudioFilters, AudioItem, IntegrityIssue } from "../../lib/api";
import { Badge, Button, Card, Checkbox, Dialog, EmptyState, Input, ProjectDot, Select, toast } from "../../components/ui";
import { formatDateTime, formatDuration } from "../../lib/dates";
import { formatBytes, formatTotalDuration } from "../settings/format";

const DURATIONS = {
  any: {},
  short: { max_duration_ms: 30_000 },
  medium: { min_duration_ms: 30_000, max_duration_ms: 120_000 },
  long: { min_duration_ms: 120_000 },
} as const;
type DurationKey = keyof typeof DURATIONS;

function errMsg(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

export default function AudioLibraryPage() {
  const { t } = useTranslation();
  const [language, setLanguage] = useState("");
  const [projectId, setProjectId] = useState("");
  const [duration, setDuration] = useState<DurationKey>("any");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [verifiedOnly, setVerifiedOnly] = useState(false);
  const [playing, setPlaying] = useState<AudioItem | null>(null);
  const [issues, setIssues] = useState<IntegrityIssue[] | null>(null);
  const [exporting, setExporting] = useState(false);

  const filters: AudioFilters = {
    language: language || undefined,
    project_id: projectId || undefined,
    from: from || undefined,
    to: to || undefined,
    verified_only: verifiedOnly || undefined,
    ...DURATIONS[duration],
  };

  // Cle "notes" : rafraichie par data://changed (nouvelle note, transcription verifiee...).
  const list = useQuery({ queryKey: ["notes", "audio-library", filters], queryFn: () => api.audio.list(filters) });
  const stats = useQuery({ queryKey: ["notes", "audio-stats"], queryFn: api.audio.stats });
  const { data: projects = [] } = useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });
  const items = list.data ?? [];
  const missing = new Set((issues ?? []).map((i) => i.note_id));

  const integrity = useMutation({
    mutationFn: api.audio.integrityCheck,
    onSuccess: (r) => {
      setIssues(r);
      toast(r.length ? "warning" : "success", r.length ? t("audioLibrary.problems", { count: r.length }) : t("audioLibrary.allGood"));
    },
    onError: (e) => toast("error", errMsg(e)),
  });

  const hasFilters = !!(language || projectId || from || to || verifiedOnly || duration !== "any");

  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-5 p-6 pb-24">
      <header className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold">{t("audioLibrary.title")}</h1>
          <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">{t("audioLibrary.subtitle")}</p>
        </div>
        <div className="flex gap-2">
          <Button onClick={() => integrity.mutate()} disabled={integrity.isPending}>
            <ShieldCheck size={14} aria-hidden /> {integrity.isPending ? t("common.loading") : t("audioLibrary.integrity")}
          </Button>
          <Button variant="primary" onClick={() => setExporting(true)} disabled={items.length === 0}>
            <Upload size={14} aria-hidden /> {t("audioLibrary.export")}
          </Button>
        </div>
      </header>

      <dl className="grid grid-cols-2 gap-3 md:grid-cols-4">
        {[
          [t("audioLibrary.statCount"), String(stats.data?.count ?? 0)],
          [t("audioLibrary.statDuration"), formatTotalDuration(stats.data?.total_duration_ms ?? 0)],
          [t("audioLibrary.statDisk"), formatBytes(stats.data?.total_bytes ?? 0)],
          [t("audioLibrary.statFree"), stats.data?.free_bytes != null ? formatBytes(stats.data.free_bytes) : "—"],
        ].map(([k, v]) => (
          <Card key={k} className="p-3">
            <dt className="text-xs text-zinc-500">{k}</dt>
            <dd className="mt-0.5 text-lg font-semibold tabular-nums">{v}</dd>
          </Card>
        ))}
      </dl>

      {issues && issues.length > 0 && (
        <Card role="alert" className="border-amber-300 bg-amber-50 text-sm text-amber-900 dark:border-amber-800 dark:bg-amber-950/40 dark:text-amber-200">
          {t("audioLibrary.problems", { count: issues.length })}
        </Card>
      )}

      <form className="flex flex-wrap items-end gap-3" aria-label={t("audioLibrary.filters")} onSubmit={(e) => e.preventDefault()}>
        <div className="w-36">
          <Select label={t("audioLibrary.language")} value={language} onChange={(e) => setLanguage(e.target.value)}>
            <option value="">{t("audioLibrary.all")}</option>
            {["fr", "mg", "en"].map((l) => (
              <option key={l} value={l}>{t(`audioLibrary.lang.${l}`)}</option>
            ))}
          </Select>
        </div>
        <div className="w-48">
          <Select label={t("audioLibrary.project")} value={projectId} onChange={(e) => setProjectId(e.target.value)}>
            <option value="">{t("audioLibrary.all")}</option>
            {projects.map((p) => (
              <option key={p.id} value={p.id}>{p.name}</option>
            ))}
          </Select>
        </div>
        <div className="w-44">
          <Select label={t("audioLibrary.durationLabel")} value={duration} onChange={(e) => setDuration(e.target.value as DurationKey)}>
            {(Object.keys(DURATIONS) as DurationKey[]).map((k) => (
              <option key={k} value={k}>{t(`audioLibrary.duration.${k}`)}</option>
            ))}
          </Select>
        </div>
        <div className="w-40"><Input label={t("audioLibrary.from")} type="date" value={from} max={to || undefined} onChange={(e) => setFrom(e.target.value)} /></div>
        <div className="w-40"><Input label={t("audioLibrary.to")} type="date" value={to} min={from || undefined} onChange={(e) => setTo(e.target.value)} /></div>
        <div className="pb-1.5"><Checkbox label={t("audioLibrary.verifiedOnly")} checked={verifiedOnly} onChange={(e) => setVerifiedOnly(e.target.checked)} /></div>
        {hasFilters && (
          <Button
            variant="ghost"
            onClick={() => {
              setLanguage(""); setProjectId(""); setDuration("any"); setFrom(""); setTo(""); setVerifiedOnly(false);
            }}
          >
            {t("audioLibrary.clear")}
          </Button>
        )}
      </form>

      {list.isLoading ? (
        <p className="text-sm text-zinc-500">{t("common.loading")}</p>
      ) : items.length === 0 ? (
        <Card>
          <EmptyState
            icon={<Headphones size={28} aria-hidden />}
            title={hasFilters ? t("audioLibrary.noMatch") : t("audioLibrary.empty")}
            hint={hasFilters ? undefined : t("audioLibrary.emptyHint")}
          />
        </Card>
      ) : (
        <Card className="overflow-x-auto p-0">
          <table className="w-full min-w-[44rem] text-left text-sm">
            <thead className="text-xs text-zinc-500">
              <tr className="border-b border-zinc-200 dark:border-zinc-800">
                <th scope="col" className="w-12 px-3 py-2"><span className="sr-only">{t("audioLibrary.play")}</span></th>
                <th scope="col" className="px-2 py-2 font-medium">{t("audioLibrary.colNote")}</th>
                <th scope="col" className="px-2 py-2 font-medium">{t("audioLibrary.project")}</th>
                <th scope="col" className="px-2 py-2 font-medium">{t("audioLibrary.language")}</th>
                <th scope="col" className="px-2 py-2 text-right font-medium">{t("audioLibrary.durationLabel")}</th>
                <th scope="col" className="px-2 py-2 text-right font-medium">{t("audioLibrary.size")}</th>
                <th scope="col" className="px-3 py-2 font-medium">{t("audioLibrary.status")}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-100 dark:divide-zinc-800">
              {items.map((it) => (
                <tr key={it.note_id} className={playing?.note_id === it.note_id ? "bg-indigo-50/60 dark:bg-indigo-950/30" : undefined}>
                  <td className="px-3 py-2">
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-label={playing?.note_id === it.note_id ? t("audioLibrary.stop") : t("audioLibrary.playNamed", { title: it.title })}
                      onClick={() => setPlaying(playing?.note_id === it.note_id ? null : it)}
                    >
                      {playing?.note_id === it.note_id ? <Pause size={14} /> : <Play size={14} />}
                    </Button>
                  </td>
                  <td className="max-w-xs px-2 py-2">
                    <Link to={`/notes/${it.note_id}`} className="block truncate font-medium hover:text-indigo-600 dark:hover:text-indigo-400">
                      {it.title || t("audioLibrary.untitled")}
                    </Link>
                    <span className="text-xs text-zinc-500">{formatDateTime(it.captured_at)}</span>
                  </td>
                  <td className="px-2 py-2">
                    <span className="inline-flex items-center gap-1.5"><ProjectDot color={it.project_color} /> {it.project_name}</span>
                  </td>
                  <td className="px-2 py-2">{it.language ? <Badge>{it.language.toUpperCase()}</Badge> : <span className="text-zinc-400">—</span>}</td>
                  <td className="px-2 py-2 text-right tabular-nums">{formatDuration(it.duration_ms)}</td>
                  <td className="px-2 py-2 text-right whitespace-nowrap text-zinc-600 tabular-nums dark:text-zinc-400">{formatBytes(it.size_bytes)}</td>
                  <td className="px-3 py-2">
                    <div className="flex flex-wrap gap-1">
                      {it.verified && <Badge tone="green"><BadgeCheck size={12} className="mr-1" aria-hidden />{t("audioLibrary.verified")}</Badge>}
                      {missing.has(it.note_id) && <Badge tone="red">{t("audioLibrary.fileProblem")}</Badge>}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </Card>
      )}

      {playing && (
        <div className="fixed inset-x-0 bottom-0 z-40 border-t border-zinc-200 bg-white/95 px-6 py-3 backdrop-blur dark:border-zinc-800 dark:bg-zinc-900/95">
          <div className="mx-auto flex max-w-6xl items-center gap-4">
            <span className="min-w-0 flex-1 truncate text-sm font-medium">{playing.title || t("audioLibrary.untitled")}</span>
            {/* eslint-disable-next-line jsx-a11y/media-has-caption */}
            <audio
              key={playing.note_id}
              controls
              autoPlay
              src={convertFileSrc(playing.path)}
              className="h-9 w-full max-w-md"
              onEnded={() => setPlaying(null)}
              onError={() => toast("error", t("audioLibrary.playError"))}
            />
          </div>
        </div>
      )}

      <ExportDialog open={exporting} onClose={() => setExporting(false)} filters={filters} count={items.length} />
    </div>
  );
}

function ExportDialog({ open: isOpen, onClose, filters, count }: { open: boolean; onClose: () => void; filters: AudioFilters; count: number }) {
  const { t } = useTranslation();
  const [asZip, setAsZip] = useState(false);
  const [busy, setBusy] = useState(false);

  const run = async () => {
    const dest = asZip
      ? await save({ defaultPath: "ai-note-dataset.zip", filters: [{ name: "ZIP", extensions: ["zip"] }] })
      : await open({ directory: true, multiple: false });
    if (typeof dest !== "string") return;
    setBusy(true);
    try {
      const r = await api.audio.exportDataset({ ...filters, dest, zip: asZip });
      toast(r.skipped ? "warning" : "success", t("audioLibrary.exported", { exported: r.exported, skipped: r.skipped }));
      onClose();
    } catch (e) {
      toast("error", errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={isOpen}
      onClose={onClose}
      title={t("audioLibrary.exportTitle")}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" onClick={run} disabled={busy}>{busy ? t("common.loading") : t("audioLibrary.exportChoose")}</Button>
        </>
      }
    >
      <p className="text-sm">{t("audioLibrary.exportBody", { count })}</p>
      <p className="mt-2 text-xs text-zinc-500">{t("audioLibrary.exportFormat")}</p>
      <div className="mt-3">
        <Checkbox label={t("audioLibrary.exportZip")} checked={asZip} onChange={(e) => setAsZip(e.target.checked)} />
      </div>
    </Dialog>
  );
}
