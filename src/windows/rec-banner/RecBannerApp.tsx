import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { api } from "../../lib/api";
import { useAppearance } from "../../lib/theme";
import { formatClock, useRecording } from "../widget/useRecording";

/** Bandeau rouge fin « ● REC 00:42 — Projet » quand le widget est masque pendant un enregistrement (F-REC-05). */
export function RecBannerApp() {
  const { t } = useTranslation();
  useAppearance();
  const rec = useRecording();
  const { data: project } = useQuery({
    queryKey: ["projects", "get", rec.project_id],
    queryFn: () => api.projects.get(rec.project_id!),
    enabled: !!rec.project_id,
  });
  return (
    <div
      role="status"
      className="flex h-full items-center justify-center gap-2 rounded-b-lg bg-red-600 px-3 text-xs font-semibold text-white shadow-md"
    >
      <span aria-hidden className="size-2 animate-pulse rounded-full bg-white" />
      <span>{t("capture.banner.rec")}</span>
      <span className="tabular-nums">{formatClock(rec.elapsed_ms)}</span>
      {project && <span className="truncate font-normal">— {project.name}</span>}
      {rec.warning_near_max && <span className="font-bold">· {t("widget.nearMax")}</span>}
    </div>
  );
}
