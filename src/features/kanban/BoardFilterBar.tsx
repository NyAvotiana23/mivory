import { useTranslation } from "react-i18next";
import { Button, Select } from "../../components/ui";
import type { DueFilter } from "../tasks/ProjectTasksTab";
import { NO_FILTERS, type BoardFilters } from "./KanbanBoard";
import type { Sort } from "./logic";

export function BoardFilterBar({ value, onChange, tags }: { value: BoardFilters; onChange: (v: BoardFilters) => void; tags: string[] }) {
  const { t } = useTranslation();
  const set = <K extends keyof BoardFilters>(k: K, v: BoardFilters[K]) => onChange({ ...value, [k]: v });
  const dirty = value.priority || value.tag || value.due || value.origin;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Select aria-label={t("tasks.priority")} className="w-auto!" value={value.priority} onChange={(e) => set("priority", e.target.value)}>
        <option value="">{t("tasks.filters.allPriorities")}</option>
        {[1, 2, 3, 4].map((p) => <option key={p} value={p}>P{p} {t(`priority.${p}`)}</option>)}
      </Select>
      <Select aria-label={t("tasks.tags")} className="w-auto!" value={value.tag} onChange={(e) => set("tag", e.target.value)}>
        <option value="">{t("tasks.filters.allTags")}</option>
        {tags.map((x) => <option key={x} value={x}>#{x}</option>)}
      </Select>
      <Select aria-label={t("tasks.due")} className="w-auto!" value={value.due} onChange={(e) => set("due", e.target.value as DueFilter)}>
        <option value="">{t("tasks.filters.allDues")}</option>
        {(["overdue", "today", "week", "none"] as const).map((d) => <option key={d} value={d}>{t(`tasks.filters.due.${d}`)}</option>)}
      </Select>
      <Select aria-label={t("tasks.filters.allOrigins")} className="w-auto!" value={value.origin} onChange={(e) => set("origin", e.target.value)}>
        <option value="">{t("tasks.filters.allOrigins")}</option>
        <option value="ai">{t("tasks.filters.origin.ai")}</option>
        <option value="manual">{t("tasks.filters.origin.manual")}</option>
      </Select>
      <Select aria-label={t("tasks.sort.label")} className="w-auto!" value={value.sort} onChange={(e) => set("sort", e.target.value as Sort)}>
        {(["manual", "priority", "due"] as const).map((s) => <option key={s} value={s}>{t("tasks.sort.label")} : {t(s === "manual" ? "tasks.sort.position" : `tasks.sort.${s}`)}</option>)}
      </Select>
      {dirty && <Button variant="ghost" size="sm" onClick={() => onChange({ ...NO_FILTERS, sort: value.sort })}>{t("tasks.filters.reset")}</Button>}
    </div>
  );
}
