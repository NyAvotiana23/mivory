import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronRight } from "lucide-react";
import { api } from "../../lib/api";
import { ProjectDot } from "../../components/ui";
import { BoardFilterBar } from "./BoardFilterBar";
import KanbanBoard, { NO_FILTERS, type BoardFilters } from "./KanbanBoard";
import { useProjects } from "../tasks/hooks";

/** Kanban global : un couloir (swimlane) par projet, replie a la demande. */
export default function KanbanPage() {
  const { t } = useTranslation();
  const { data: projects = [] } = useProjects();
  const [filters, setFilters] = useState<BoardFilters>(NO_FILTERS);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const { data: tasks = [] } = useQuery({ queryKey: ["tasks", "board", "all"], queryFn: () => api.tasks.list({ include_done: true }) });
  const tags = [...new Set(tasks.flatMap((x) => x.tags))].sort();
  const toggle = (id: string) =>
    setCollapsed((s) => {
      const n = new Set(s);
      if (!n.delete(id)) n.add(id);
      return n;
    });

  return (
    <div className="px-6 pt-5 pb-8">
      <h1 className="mb-3 text-xl font-semibold">{t("kanban.globalTitle")}</h1>
      <BoardFilterBar value={filters} onChange={setFilters} tags={tags} />
      <div className="mt-4 flex flex-col gap-5">
        {projects.map((p) => {
          const closed = collapsed.has(p.id);
          return (
            <section key={p.id} aria-label={p.name}>
              <button
                type="button"
                aria-expanded={!closed}
                aria-label={`${closed ? t("kanban.expand") : t("kanban.collapse")} : ${p.name}`}
                onClick={() => toggle(p.id)}
                className="mb-2 flex items-center gap-2 text-sm font-semibold hover:text-indigo-600"
              >
                {closed ? <ChevronRight size={14} aria-hidden /> : <ChevronDown size={14} aria-hidden />}
                <ProjectDot color={p.color} /> {p.name}
              </button>
              {!closed && <KanbanBoard projectId={p.id} filters={filters} />}
            </section>
          );
        })}
      </div>
    </div>
  );
}
