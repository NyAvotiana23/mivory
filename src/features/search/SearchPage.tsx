import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Search } from "lucide-react";
import { Input, Select, EmptyState } from "../../components/ui";
import { NoteRow } from "../notes/noteUi";
import { useProjects } from "../tasks/hooks";
import { TaskRow } from "../tasks/TaskRow";
import { useSearch } from "./useSearch";

export default function SearchPage() {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const [project, setProject] = useState("");
  const { data: projects = [] } = useProjects();
  const { q, items, loading } = useSearch(query, project || undefined);
  const notes = items.flatMap((i) => (i.type === "note" ? [i.note] : []));
  const tasks = items.flatMap((i) => (i.type === "task" ? [i.task] : []));

  return (
    <div className="mx-auto max-w-3xl px-6 pt-5 pb-8">
      <h1 className="mb-3 text-xl font-semibold">{t("search.title")}</h1>
      <div className="flex gap-2">
        <div className="relative flex-1">
          <Search size={14} aria-hidden className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-zinc-400" />
          <Input autoFocus aria-label={t("search.title")} placeholder={t("search.placeholder")} value={query} onChange={(e) => setQuery(e.target.value)} className="pl-8" />
        </div>
        <Select aria-label={t("search.scope")} className="w-48!" value={project} onChange={(e) => setProject(e.target.value)}>
          <option value="">{t("search.allProjects")}</option>
          {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </Select>
      </div>
      <div className="mt-4" aria-live="polite">
        {!q ? (
          <EmptyState title={t("search.title")} hint={t("search.hint")} />
        ) : loading ? null : items.length === 0 ? (
          <EmptyState title={t("search.empty", { q })} />
        ) : (
          <div className="flex flex-col gap-5">
            {notes.length > 0 && (
              <section aria-label={t("search.notes")}>
                <h2 className="mb-1 px-2 text-xs font-semibold tracking-wide text-zinc-500 uppercase">{t("search.notes")}</h2>
                {notes.map((n) => <NoteRow key={n.id} note={n} highlight />)}
              </section>
            )}
            {tasks.length > 0 && (
              <section aria-label={t("search.tasks")}>
                <h2 className="mb-1 px-2 text-xs font-semibold tracking-wide text-zinc-500 uppercase">{t("search.tasks")}</h2>
                {tasks.map((x) => <TaskRow key={x.id} task={x} showProject />)}
              </section>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
