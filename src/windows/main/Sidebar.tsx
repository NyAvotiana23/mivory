import { useState } from "react";
import { NavLink } from "react-router";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import clsx from "clsx";
import { CalendarDays, CalendarRange, Headphones, KanbanSquare, LayoutDashboard, Plus, Search, Settings, Sun, Star, Trash2 } from "lucide-react";
import { api } from "../../lib/api";
import { ProjectDot } from "../../components/ui";
import { CreateProjectDialog } from "../../features/projects/CreateProjectDialog";

const link = ({ isActive }: { isActive: boolean }) =>
  clsx(
    "flex items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-sm transition-colors",
    isActive
      ? "bg-indigo-50 font-medium text-indigo-700 dark:bg-indigo-950/60 dark:text-indigo-300"
      : "text-zinc-700 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800/70",
  );

export function Sidebar() {
  const { t } = useTranslation();
  const [creating, setCreating] = useState(false);
  const { data: projects = [] } = useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });

  const items = [
    { to: "/today", icon: Sun, label: t("nav.today") },
    { to: "/dashboard", icon: LayoutDashboard, label: t("nav.dashboard") },
    { to: "/planning", icon: CalendarDays, label: t("nav.planning") },
    { to: "/kanban", icon: KanbanSquare, label: t("nav.kanban") },
    { to: "/audio", icon: Headphones, label: t("nav.audio") },
    { to: "/search", icon: Search, label: `${t("nav.search")}  Ctrl+K` },
    { to: "/trash", icon: Trash2, label: t("trash.title") },
  ];

  return (
    <aside className="flex h-full w-60 shrink-0 flex-col gap-4 border-r border-zinc-200 bg-zinc-50 p-3 dark:border-zinc-800 dark:bg-zinc-900/50">
      <div className="flex items-center gap-2 px-2.5 pt-1 text-base font-semibold">
        <CalendarRange size={18} className="text-indigo-600" aria-hidden /> ai-note
      </div>
      <nav aria-label={t("nav.mainNav")} className="flex flex-col gap-0.5">
        {items.map((i) => (
          <NavLink key={i.to} to={i.to} className={link}>
            <i.icon size={16} aria-hidden /> <span className="truncate">{i.label}</span>
          </NavLink>
        ))}
      </nav>

      <div className="flex min-h-0 flex-1 flex-col gap-1">
        <div className="flex items-center justify-between px-2.5">
          <span className="text-xs font-semibold tracking-wide text-zinc-500 uppercase">{t("nav.projects")}</span>
          <button
            type="button"
            aria-label={t("nav.newProject")}
            title={t("nav.newProject")}
            onClick={() => setCreating(true)}
            className="rounded-md p-1 text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-800"
          >
            <Plus size={14} />
          </button>
        </div>
        <nav aria-label={t("nav.projects")} className="flex min-h-0 flex-col gap-0.5 overflow-auto">
          {projects.map((p) => (
            <NavLink key={p.id} to={`/projects/${p.id}`} className={link}>
              <ProjectDot color={p.color} />
              <span className="flex-1 truncate">{p.name}</span>
              {p.is_favorite && <Star size={12} className="text-amber-500" aria-hidden />}
              {p.task_count > 0 && <span className="text-xs text-zinc-500">{p.task_count}</span>}
            </NavLink>
          ))}
        </nav>
      </div>

      <NavLink to="/settings" className={link}>
        <Settings size={16} aria-hidden /> {t("nav.settings")}
      </NavLink>
      <CreateProjectDialog open={creating} onClose={() => setCreating(false)} />
    </aside>
  );
}
