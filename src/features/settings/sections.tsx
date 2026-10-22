// Sections "simples" des Parametres : General, Capture, Widget, IA, Langues, Audio, Avance.
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { open, save } from "@tauri-apps/plugin-dialog";
import { Download, Upload } from "lucide-react";
import { api } from "../../lib/api";
import type { IntegrityIssue } from "../../lib/api";
import { Badge, Button, toast } from "../../components/ui";
import { Row, Section, SettingRow, Switch, ResetButton, FlagRow, Plugged, errMsg, useFlags, useSchema, hasPlugged } from "./settingsUi";
import { McpSection } from "./McpSettings";
import { checkForUpdate, installAndRestart } from "./updater";
import type { UpdateCheck } from "./updater";
import { formatBytes } from "./format";

export function GeneralSection() {
  const { t } = useTranslation();
  const { data: info } = useQuery({ queryKey: ["settings", "runtime"], queryFn: api.app.runtimeInfo });
  const [state, setState] = useState<UpdateCheck | "checking" | "installing" | null>(null);

  const run = async () => {
    setState("checking");
    setState(await checkForUpdate());
  };
  const install = async () => {
    if (typeof state !== "object" || state?.status !== "available") return;
    setState("installing");
    try {
      await installAndRestart(state.update);
    } catch (e) {
      toast("error", errMsg(e));
      setState(state);
    }
  };

  let msg = "";
  if (state === "checking") msg = t("settings.update.checking");
  else if (state === "installing") msg = t("settings.update.installing");
  else if (state && state.status === "uptodate") msg = t("settings.update.upToDate");
  else if (state && state.status === "unavailable") msg = t("settings.update.unavailable");
  else if (state && state.status === "available") msg = t("settings.update.available", { version: state.update.version });

  return (
    <>
      <Section title={t("settings.general.appearance")}>
        <SettingRow k="app.ui_language" />
        <SettingRow k="app.theme" />
      </Section>
      <Section title={t("settings.general.startup")}>
        <SettingRow k="app.autostart" />
      </Section>
      <Section title={t("settings.update.title")} description={t("settings.update.hint")}>
        <Row label={t("settings.update.version", { version: info?.version ?? "…" })} hint={<span role="status">{msg}</span>}>
          {typeof state === "object" && state?.status === "available" ? (
            <Button variant="primary" onClick={install}>{t("settings.update.install")}</Button>
          ) : (
            <Button onClick={run} disabled={state === "checking" || state === "installing"}>{t("settings.update.check")}</Button>
          )}
        </Row>
      </Section>
    </>
  );
}

/** Repli generique : toutes les cles d'une categorie du schema. */
function GenericCategory({ category }: { category: string }) {
  const { data } = useSchema();
  return (
    <>
      {(data?.settings ?? []).filter((d) => d.category === category && d.kind.type !== "object" && d.kind.type !== "str_list").map((d) => (
        <SettingRow key={d.key} k={d.key} />
      ))}
    </>
  );
}

export function CaptureSection() {
  const { t } = useTranslation();
  return (
    <Plugged
      name="CaptureSettings"
      fallback={
        <Section title={t("settings.categories.capture")}>
          <GenericCategory category="capture" />
        </Section>
      }
    />
  );
}

export function WidgetSection() {
  const { t } = useTranslation();
  return (
    <Section title={t("settings.categories.widget")}>
      <SettingRow k="widget.visible" />
      <SettingRow k="widget.expanded" />
      <SettingRow k="widget.opacity" />
      <FlagRow flag="widget.rec_banner" label={t("settings.widget.recBanner")} hint={t("settings.widget.recBannerHint")} />
      <FlagRow flag="widget.auto_hide_fullscreen" label={t("settings.widget.autoHide")} />
    </Section>
  );
}

export function AiSection() {
  const { t } = useTranslation();
  return (
    <>
      <Plugged
        name="AiSettings"
        fallback={
          <Section title={t("settings.categories.ai")}>
            <SettingRow k="ai.stt_profile" />
            <SettingRow k="ai.llm_profile" />
          </Section>
        }
      />
      {hasPlugged("PrivacyPanel") && <Plugged name="PrivacyPanel" />}
    </>
  );
}

export function LanguagesSection() {
  const { t } = useTranslation();
  return (
    <Section title={t("settings.categories.languages")} description={t("settings.languages.hint")}>
      <SettingRow k="app.ui_language" />
      <SettingRow k="ai.analysis_language" />
      <SettingRow k="capture.forced_language" />
    </Section>
  );
}

export function AudioSection() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { data: stats } = useQuery({ queryKey: ["notes", "audio-stats"], queryFn: api.audio.stats });
  const [issues, setIssues] = useState<IntegrityIssue[] | null>(null);
  const [busy, setBusy] = useState(false);

  const check = async () => {
    setBusy(true);
    try {
      setIssues(await api.audio.integrityCheck());
    } catch (e) {
      toast("error", errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <Section title={t("settings.audio.usage")}>
        <Row
          label={t("settings.audio.diskUsed", { size: formatBytes(stats?.total_bytes ?? 0), count: stats?.count ?? 0 })}
          hint={stats?.free_bytes != null ? t("settings.audio.diskFree", { size: formatBytes(stats.free_bytes) }) : undefined}
        >
          <Button onClick={() => navigate("/audio")}>{t("settings.audio.openLibrary")}</Button>
        </Row>
        <SettingRow k="audio.low_disk_threshold_gb" />
      </Section>
      <Section title={t("settings.audio.integrity")} description={t("settings.audio.integrityHint")}>
        <FlagRow flag="audio.integrity_check_on_start" label={t("settings.audio.checkOnStart")} />
        <Row label={t("settings.audio.checkNow")} hint={issues && (issues.length === 0 ? t("settings.audio.allGood") : t("settings.audio.problems", { count: issues.length }))}>
          <Button onClick={check} disabled={busy}>{busy ? t("common.loading") : t("settings.audio.check")}</Button>
        </Row>
        {issues && issues.length > 0 && (
          <ul className="max-h-56 divide-y divide-zinc-100 overflow-auto px-4 text-sm dark:divide-zinc-800">
            {issues.map((i) => (
              <li key={i.note_id} className="flex items-center gap-2 py-2">
                <Badge tone={i.problem === "missing" ? "amber" : "red"}>{t(`settings.audio.problem.${i.problem}`)}</Badge>
                <button type="button" className="truncate text-left text-indigo-600 hover:underline dark:text-indigo-400" onClick={() => navigate(`/notes/${i.note_id}`)}>
                  {i.path}
                </button>
              </li>
            ))}
          </ul>
        )}
      </Section>
    </>
  );
}

export function AdvancedSection() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const qc = useQueryClient();
  const { flags, set, reset } = useFlags();
  const { data: info } = useQuery({ queryKey: ["settings", "runtime"], queryFn: api.app.runtimeInfo });

  const exportSettings = async () => {
    const path = await save({ defaultPath: "ai-note-settings.json", filters: [{ name: "JSON", extensions: ["json"] }] });
    if (!path) return;
    try {
      await api.settings.exportTo(path);
      toast("success", t("settings.advanced.exported"));
    } catch (e) {
      toast("error", errMsg(e));
    }
  };
  const importSettings = async () => {
    const path = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
    if (typeof path !== "string") return;
    try {
      const r = await api.settings.importFrom(path);
      qc.invalidateQueries({ queryKey: ["settings"] });
      toast(r.skipped ? "warning" : "success", t("settings.advanced.imported", { applied: r.applied, skipped: r.skipped }));
    } catch (e) {
      toast("error", errMsg(e));
    }
  };

  return (
    <>
      <Section title={t("settings.advanced.flags")} description={t("settings.advanced.flagsHint")}>
        {flags.map((f) => (
          <Row key={f.key} label={f.key} hint={f.description}>
            {f.enabled !== f.default && <ResetButton onClick={() => reset.mutate(f.key)} />}
            <Badge tone={f.enabled === f.default ? "neutral" : "accent"}>
              {f.enabled === f.default ? t("settings.advanced.default") : t("settings.advanced.modified")}
            </Badge>
            <Switch checked={f.enabled} label={f.key} onChange={(enabled) => set.mutate({ key: f.key, enabled })} />
          </Row>
        ))}
      </Section>
      <McpSection />
      <Section title={t("settings.advanced.transfer")} description={t("settings.advanced.transferHint")}>
        <Row label={t("settings.advanced.exportSettings")}>
          <Button onClick={exportSettings}><Download size={14} aria-hidden /> {t("settings.advanced.export")}</Button>
        </Row>
        <Row label={t("settings.advanced.importSettings")}>
          <Button onClick={importSettings}><Upload size={14} aria-hidden /> {t("settings.advanced.import")}</Button>
        </Row>
      </Section>
      <Section title={t("settings.advanced.about")}>
        <div className="px-4 py-3 text-sm">
          <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5">
            <dt className="text-zinc-500">{t("settings.advanced.version")}</dt>
            <dd>{info?.version}</dd>
            <dt className="text-zinc-500">{t("settings.advanced.dataDir")}</dt>
            <dd className="font-mono text-xs break-all">{info?.data_dir}</dd>
            <dt className="text-zinc-500">{t("settings.advanced.mode")}</dt>
            <dd>{info?.safe_mode ? <Badge tone="amber">--safe-mode</Badge> : t("settings.advanced.normal")}</dd>
          </dl>
        </div>
        <Row label={t("settings.advanced.wizard")} hint={t("settings.advanced.wizardHint")}>
          <Button onClick={() => navigate("/onboarding")}>{t("settings.advanced.wizardOpen")}</Button>
        </Row>
      </Section>
    </>
  );
}
