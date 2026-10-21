import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Download } from "lucide-react";
import { api, type NoteFilters, type NoteKind, type NoteStatus } from "../../lib/api";
import { Button, Checkbox, EmptyState, Input, Select } from "../../components/ui";
import { exportMarkdown } from "./exportMd";
import { NoteRow } from "./noteUi";

const STATUSES: NoteStatus[] = ["saved", "transcribing", "transcribed", "analyzing", "analyzed", "error_stt", "error_llm"];
const LANGS = ["fr", "mg", "en"];

export default function ProjectNotesTab({ projectId }: { projectId: string }) {
  const { t } = useTranslation();
  const [f, setF] = useState({ from: "", to: "", language: "", category: "", topic: "", kind: "", status: "", archived: false });
  const set = <K extends keyof typeof f>(k: K, v: (typeof f)[K]) => setF((x) => ({ ...x, [k]: v }));
  const filters: NoteFilters = {
    project_id: projectId,
    archived: f.archived,
    ...(f.from && { from: f.from }),
    ...(f.to && { to: f.to }),
    ...(f.language && { language: f.language }),
    ...(f.category && { category: f.category }),
    ...(f.topic.trim() && { topic: f.topic.trim() }),
    ...(f.kind && { kind: f.kind as NoteKind }),
    ...(f.status && { status: f.status as NoteStatus }),
  };
  const { data: notes = [], isLoading } = useQuery({ queryKey: ["notes", "list", filters], queryFn: () => api.notes.list(filters) });
  // Categories proposees = celles vues dans le projet (sans les autres filtres).
  const { data: base = [] } = useQuery({ queryKey: ["notes", "list", { project_id: projectId }], queryFn: () => api.notes.list({ project_id: projectId }) });
  const categories = [...new Set(base.map((n) => n.category).filter((c): c is string => !!c))].sort();
  const dirty = Object.entries(f).some(([k, v]) => (k === "archived" ? v : !!v));

  return (
    <div className="flex flex-col gap-4 py-4">
      <div className="flex flex-wrap items-end gap-2">
        <Input label={t("notes.filters.from")} type="date" value={f.from} onChange={(e) => set("from", e.target.value)} className="w-auto!" />
        <Input label={t("notes.filters.to")} type="date" value={f.to} onChange={(e) => set("to", e.target.value)} className="w-auto!" />
        <Select aria-label={t("notes.filters.language")} className="w-auto!" value={f.language} onChange={(e) => set("language", e.target.value)}>
          <option value="">{t("notes.filters.allLanguages")}</option>
          {LANGS.map((l) => <option key={l} value={l}>{t(`notes.lang.${l}`)}</option>)}
        </Select>
        <Select aria-label={t("notes.filters.category")} className="w-auto!" value={f.category} onChange={(e) => set("category", e.target.value)}>
          <option value="">{t("notes.filters.allCategories")}</option>
          {categories.map((c) => <option key={c} value={c}>{c}</option>)}
        </Select>
        <Input aria-label={t("notes.filters.topic")} placeholder={t("notes.filters.topic")} value={f.topic} onChange={(e) => set("topic", e.target.value)} className="w-32!" />
        <Select aria-label={t("notes.filters.kind")} className="w-auto!" value={f.kind} onChange={(e) => set("kind", e.target.value)}>
          <option value="">{t("notes.filters.allKinds")}</option>
          <option value="voice">{t("notes.kind.voice")}</option>
          <option value="text">{t("notes.kind.text")}</option>
        </Select>
        <Select aria-label={t("notes.filters.status")} className="w-auto!" value={f.status} onChange={(e) => set("status", e.target.value)}>
          <option value="">{t("notes.filters.allStatuses")}</option>
          {STATUSES.map((s) => <option key={s} value={s}>{t(`noteStatus.${s}`)}</option>)}
        </Select>
        <Checkbox label={t("notes.filters.archived")} checked={f.archived} onChange={(e) => set("archived", e.target.checked)} />
        {dirty && <Button variant="ghost" size="sm" onClick={() => setF({ from: "", to: "", language: "", category: "", topic: "", kind: "", status: "", archived: false })}>{t("notes.filters.reset")}</Button>}
        <Button size="sm" className="ml-auto" onClick={() => exportMarkdown({ project_id: projectId }, "project")}>
          <Download size={14} /> {t("notes.export")}
        </Button>
      </div>
      {isLoading ? (
        <div className="flex flex-col gap-1" aria-busy>{[0, 1, 2].map((i) => <div key={i} className="h-16 animate-pulse rounded-lg bg-zinc-100 dark:bg-zinc-800" />)}</div>
      ) : notes.length === 0 ? (
        <EmptyState title={t("notes.empty")} hint={t("notes.emptyHint")} />
      ) : (
        <div className="flex flex-col">{notes.map((n) => <NoteRow key={n.id} note={n} />)}</div>
      )}
    </div>
  );
}
