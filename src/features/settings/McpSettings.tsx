// Parametres > Avance : acces des assistants IA via le serveur MCP local (127.0.0.1).
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { relaunch } from "@tauri-apps/plugin-process";
import { Copy, RefreshCw, RotateCcw } from "lucide-react";
import { api, errMsg } from "../../lib/api";
import { Button, toast, toastError } from "../../components/ui";
import { Row, Section, SettingRow, useSettingEntries } from "./settingsUi";
import { q } from "../../lib/queries";

export function McpSection() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const { value } = useSettingEntries();
  const enabled = value<boolean>("mcp.enabled", false);
  const { data: token } = useQuery({ ...q.settings.mcpToken(), enabled });

  const url = `http://127.0.0.1:${value<number>("mcp.port", 7878)}/mcp`;
  const auth = `Authorization: Bearer ${token ?? ""}`;
  const claudeCode = `claude mcp add --transport http ai-note ${url} --header "${auth}"`;
  const claudeDesktop = JSON.stringify({ mcpServers: { "ai-note": { command: "npx", args: ["-y", "mcp-remote", url, "--header", auth] } } }, null, 2);

  const copy = (text: string) =>
    navigator.clipboard.writeText(text).then(
      () => toast("success", t("settings.advanced.mcp.copied")),
      toastError,
    );
  const regenerate = async () => {
    try {
      await api.mcp.tokenRegenerate();
      qc.invalidateQueries(q.settings.mcpToken());
      toast("success", t("settings.advanced.mcp.regenerated"));
    } catch (e) {
      toast("error", errMsg(e));
    }
  };

  return (
    <Section title={t("settings.advanced.mcp.title")} description={t("settings.advanced.mcp.hint")}>
      <SettingRow k="mcp.enabled" />
      <SettingRow k="mcp.port" />
      <Row label={t("settings.advanced.mcp.restart")} hint={t("settings.advanced.mcp.restartHint")}>
        <Button onClick={() => relaunch()}><RotateCcw size={14} aria-hidden /> {t("settings.advanced.mcp.restart")}</Button>
      </Row>
      {enabled && token && (
        <>
          <Row label={t("settings.advanced.mcp.url")} hint={<span className="font-mono">{url}</span>}>
            <Button onClick={() => copy(url)}><Copy size={14} aria-hidden /> {t("settings.advanced.mcp.copy")}</Button>
          </Row>
          <Row label={t("settings.advanced.mcp.token")} hint={t("settings.advanced.mcp.tokenHint")}>
            <Button onClick={() => copy(token)}><Copy size={14} aria-hidden /> {t("settings.advanced.mcp.copyToken")}</Button>
            <Button onClick={regenerate}><RefreshCw size={14} aria-hidden /> {t("settings.advanced.mcp.regenerate")}</Button>
          </Row>
          <Row label={t("settings.advanced.mcp.claudeCode")} hint={t("settings.advanced.mcp.claudeCodeHint")}>
            <Button onClick={() => copy(claudeCode)}><Copy size={14} aria-hidden /> {t("settings.advanced.mcp.copy")}</Button>
          </Row>
          <Row label={t("settings.advanced.mcp.claudeDesktop")} hint={t("settings.advanced.mcp.claudeDesktopHint")}>
            <Button onClick={() => copy(claudeDesktop)}><Copy size={14} aria-hidden /> {t("settings.advanced.mcp.copy")}</Button>
          </Row>
        </>
      )}
    </Section>
  );
}
