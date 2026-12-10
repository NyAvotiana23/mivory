import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useAppearance } from "../../lib/theme";
import { useRecording } from "../widget/useRecording";
import { formatDuration } from "../../lib/dates";
import { q } from "../../lib/queries";

/** Bandeau rouge fin « ● REC 00:42 — Projet » quand le widget est masque pendant un enregistrement (F-REC-05). */
export function RecBannerApp() {
  const { t } = useTranslation();
  useAppearance();
  const rec = useRecording();
  const { data: project } = useQuery(q.projects.get(rec.project_id ?? ""));
  return (
    <div
      role="status"
      className="flex h-full items-center justify-center gap-2 rounded-b-lg bg-red-600 px-3 text-xs font-medium text-white shadow-md"
    >
      <span aria-hidden className="size-2 animate-pulse rounded-full bg-white" />
      <span>{t("capture.banner.rec")}</span>
      <span className="font-mono tabular-nums">{formatDuration(rec.elapsed_ms)}</span>
      {project && <span className="truncate font-normal">— {project.name}</span>}
      {rec.warning_near_max && <span className="font-medium">· {t("widget.nearMax")}</span>}
    </div>
  );
}
