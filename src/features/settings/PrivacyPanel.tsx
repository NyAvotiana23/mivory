// « Où vont mes données » : ce qui sort du poste, vers qui, et ce qui reste local.
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Badge } from "../../components/ui";
import { Section, useSettingEntries } from "./settingsUi";
import { q } from "../../lib/queries";

function host(url: string | null | undefined, fallback: string): string {
  if (!url) return fallback;
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

export function PrivacyPanel() {
  const { t } = useTranslation();
  const { value } = useSettingEntries();
  const { data: profiles = [] } = useQuery(q.settings.aiProfiles());
  const { data: info } = useQuery(q.settings.runtime());
  const stt = profiles.find((p) => p.id === value("ai.stt_profile", ""));
  const llm = profiles.find((p) => p.id === value("ai.llm_profile", ""));
  const smtp = value<string>("smtp.host", "");

  const rows: { what: string; where: string; tone: "amber" | "green" }[] = [
    { what: t("ai.privacy.audio"), where: `${host(stt?.base_url, stt ? t("ai.privacy.providerDefault") : "—")} (${stt?.model ?? "—"})`, tone: "amber" },
    { what: t("ai.privacy.text"), where: `${host(llm?.base_url, llm?.kind === "anthropic" ? "api.anthropic.com" : "—")} (${llm?.model ?? "—"})`, tone: "amber" },
    { what: t("ai.privacy.digest"), where: smtp || "—", tone: "amber" },
    { what: t("ai.privacy.notes"), where: t("ai.privacy.local", { dir: info?.data_dir ?? "%APPDATA%\\ai-note" }), tone: "green" },
    { what: t("ai.privacy.keys"), where: t("ai.privacy.keysWhere"), tone: "green" },
  ];

  return (
    <Section title={t("ai.privacy.title")} description={t("ai.privacy.intro")}>
      <ul className="divide-y divide-line">
        {rows.map((r) => (
          <li key={r.what} className="flex flex-col gap-1 px-4 py-3 sm:flex-row sm:items-center sm:justify-between">
            <span className="text-sm">{r.what}</span>
            <span className="flex items-center gap-2 text-sm">
              <Badge tone={r.tone}>{r.tone === "green" ? t("ai.privacy.stays") : t("ai.privacy.leaves")}</Badge>
              <span className="font-mono text-xs break-all">{r.where}</span>
            </span>
          </li>
        ))}
      </ul>
      <p className="px-4 py-3 text-xs text-ink-3">{t("ai.privacy.never")}</p>
    </Section>
  );
}

export default PrivacyPanel;
