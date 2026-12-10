import { useState } from "react";
import { NavLink } from "react-router";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import clsx from "clsx";
import { CalendarDays, Headphones, KanbanSquare, LayoutDashboard, Plus, Search, Settings, Sun, Star, Trash2 } from "lucide-react";
import { q } from "../../lib/queries";
import { Kbd, ProjectDot } from "../../components/ui";
import { CreateProjectDialog } from "../../features/projects/CreateProjectDialog";

// Lignes de 32 px, colonne d'icones de 16 px, ecart icone-libelle fixe : tout s'aligne.
const link = ({ isActive }: { isActive: boolean }) =>
  clsx(
    "flex h-8 items-center gap-2.5 rounded-lg px-2.5 text-sm transition-colors",
    isActive ? "bg-surface font-medium text-ink shadow-[0_0_0_1px_var(--line)]" : "text-ink-2 hover:bg-hover hover:text-ink",
  );

/** Logo : voyant d'enregistrement + nom. Le point rouge est celui du widget et du bandeau REC. */
function Wordmark() {
  return (
    <div className="flex h-8 items-center gap-2 px-2.5 text-[15px] font-medium text-ink">
      <span aria-hidden className="size-2.5 rounded-full bg-red-600 ring-2 ring-red-600/15" />
      ai-note
    </div>
  );
}

export function Sidebar() {
  const { t } = useTranslation();
  const [creating, setCreating] = useState(false);
  const { data: projects = [] } = useQuery(q.projects.list());

  const items = [
    { to: "/today", icon: Sun, label: t("nav.today") },
    { to: "/dashboard", icon: LayoutDashboard, label: t("nav.dashboard") },
    { to: "/planning", icon: CalendarDays, label: t("nav.planning") },
    { to: "/kanban", icon: KanbanSquare, label: t("nav.kanban") },
    { to: "/audio", icon: Headphones, label: t("nav.audio") },
  ];

  return (
    <aside className="flex h-full w-60 shrink-0 flex-col border-r border-line bg-sunken px-3 pt-4 pb-3">
      <Wordmark />

      <NavLink to="/search" className={(s) => clsx(link(s), "mt-4")}>
        <Search size={16} aria-hidden />
        <span className="flex-1 truncate">{t("nav.search")}</span>
        <Kbd>Ctrl K</Kbd>
      </NavLink>

      <nav aria-label={t("nav.mainNav")} className="mt-2 flex flex-col gap-0.5">
        {items.map((i) => (
          <NavLink key={i.to} to={i.to} className={link}>
            <i.icon size={16} aria-hidden /> <span className="truncate">{i.label}</span>
          </NavLink>
        ))}
      </nav>

      <div className="mt-6 flex min-h-0 flex-1 flex-col">
        <div className="mb-1 flex h-7 items-center justify-between pr-1 pl-2.5">
          <span className="text-xs text-ink-3">{t("nav.projects")}</span>
          <button
            type="button"
            aria-label={t("nav.newProject")}
            title={t("nav.newProject")}
            onClick={() => setCreating(true)}
            className="grid size-6 place-items-center rounded-md text-ink-3 transition-colors hover:bg-hover hover:text-ink"
          >
            <Plus size={14} />
          </button>
        </div>
        <nav aria-label={t("nav.projects")} className="flex min-h-0 flex-col gap-0.5 overflow-auto">
          {projects.map((p) => (
            <NavLink key={p.id} to={`/projects/${p.id}`} className={link}>
              <span className="grid size-4 shrink-0 place-items-center"><ProjectDot color={p.color} /></span>
              <span className="flex-1 truncate">{p.name}</span>
              {p.is_favorite && <Star size={12} className="shrink-0 fill-current text-ink-3" aria-label={t("nav.favorite")} />}
              {p.task_count > 0 && <span className="font-mono text-xs text-ink-3 tabular-nums">{p.task_count}</span>}
            </NavLink>
          ))}
        </nav>
      </div>

      <div className="mt-2 flex flex-col gap-0.5 border-t border-line pt-2">
        <NavLink to="/trash" className={link}>
          <Trash2 size={16} aria-hidden /> <span className="truncate">{t("trash.title")}</span>
        </NavLink>
        <NavLink to="/settings" className={link}>
          <Settings size={16} aria-hidden /> <span className="truncate">{t("nav.settings")}</span>
        </NavLink>
      </div>
      <CreateProjectDialog open={creating} onClose={() => setCreating(false)} />
    </aside>
  );
}
