import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate, useParams } from "react-router";
import { api } from "../../lib/api";
import { Badge, EmptyState, Tabs } from "../../components/ui";
import { ProjectIcon } from "./projectUi";
import ProjectSettingsTab from "./ProjectSettingsTab";
import ProjectDashboardTab from "../dashboard/ProjectDashboardTab";
import ProjectPlanningTab from "../planning/ProjectPlanningTab";
import ProjectNotesTab from "../notes/ProjectNotesTab";
import ProjectTasksTab from "../tasks/ProjectTasksTab";
import ProjectKanbanTab from "../kanban/ProjectKanbanTab";

const TABS = ["dashboard", "planning", "notes", "tasks", "kanban", "settings"] as const;
type Tab = (typeof TABS)[number];

/** Route : /projects/:id/<tab> (defaut : dashboard). */
export default function ProjectPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { id = "", "*": rest } = useParams();
  const tab: Tab = (TABS as readonly string[]).includes(rest ?? "") ? (rest as Tab) : "dashboard";
  const { data: project, isLoading } = useQuery({
    queryKey: ["projects", "get", id],
    queryFn: () => api.projects.get(id),
    enabled: !!id,
    retry: false,
  });

  if (isLoading) return <div className="p-6 text-zinc-500">{t("common.loading")}</div>;
  if (!project) return <EmptyState title={t("projects.notFound")} />;

  return (
    <div className="flex h-full flex-col">
      <header className="flex items-center gap-3 px-6 pt-5">
        <ProjectIcon name={project.icon} size={20} color={project.color} />
        <h1 className="text-xl font-semibold">{project.name}</h1>
        {project.is_default && <Badge tone="accent">{t("projects.defaultBadge")}</Badge>}
        {project.is_archived && <Badge>{t("common.archive")}</Badge>}
      </header>
      <div className="px-6 pt-3">
        <Tabs
          label={project.name}
          value={tab}
          onChange={(x) => navigate(`/projects/${id}/${x}`)}
          items={TABS.map((x) => ({ id: x, label: t(`projects.tabs.${x}`) }))}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-auto px-6">
        {tab === "dashboard" && <ProjectDashboardTab projectId={id} />}
        {tab === "planning" && <ProjectPlanningTab projectId={id} />}
        {tab === "notes" && <ProjectNotesTab projectId={id} />}
        {tab === "tasks" && <ProjectTasksTab projectId={id} />}
        {tab === "kanban" && <ProjectKanbanTab projectId={id} />}
        {tab === "settings" && <ProjectSettingsTab project={project} />}
      </div>
    </div>
  );
}
