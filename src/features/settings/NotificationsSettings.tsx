// Parametres > Notifications : SMTP (preset Gmail), recapitulatif quotidien, toasts + ne pas deranger.
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Mail, Trash2 } from "lucide-react";
import { api } from "../../lib/api";
import { Button, Checkbox, Input, toast } from "../../components/ui";
import { DigestLog, DigestPreviewAndSend } from "../digest/DigestPanel";
import { FlagRow, Row, Section, SettingRow, errMsg, useSaveSetting, useSchema, useSettingEntries } from "./settingsUi";

/** Formulaire e-mail reutilise par l'assistant de premier lancement. */
export function SmtpForm() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [password, setPassword] = useState("");
  const [testing, setTesting] = useState(false);
  const { data: hasPwd } = useQuery({ queryKey: ["settings", "secret", "smtp_password"], queryFn: () => api.secrets.has("smtp_password") });

  const gmail = async () => {
    try {
      await Promise.all([
        api.settings.set("smtp.host", "smtp.gmail.com"),
        api.settings.set("smtp.port", 587),
        api.settings.set("smtp.security", "starttls"),
      ]);
      qc.invalidateQueries({ queryKey: ["settings"] });
      toast("success", t("settings.smtp.gmailApplied"));
    } catch (e) {
      toast("error", errMsg(e));
    }
  };
  const savePwd = async () => {
    try {
      await api.secrets.set("smtp_password", password.replace(/\s+/g, "")); // Gmail affiche le mot de passe d'application par blocs de 4
      setPassword("");
      qc.invalidateQueries({ queryKey: ["settings", "secret"] });
      toast("success", t("settings.smtp.passwordSaved"));
    } catch (e) {
      toast("error", errMsg(e));
    }
  };
  const delPwd = async () => {
    await api.secrets.delete("smtp_password");
    qc.invalidateQueries({ queryKey: ["settings", "secret"] });
  };
  const test = async () => {
    setTesting(true);
    try {
      const to = await api.digest.sendTest();
      toast("success", t("settings.smtp.testSent", { to }));
    } catch (e) {
      toast("error", errMsg(e));
    } finally {
      setTesting(false);
    }
  };

  return (
    <>
      <Row label={t("settings.smtp.preset")} hint={t("settings.smtp.presetHint")}>
        <Button onClick={gmail}><Mail size={14} aria-hidden /> Gmail</Button>
      </Row>
      <SettingRow k="smtp.host" />
      <SettingRow k="smtp.port" />
      <SettingRow k="smtp.security" />
      <SettingRow k="smtp.username" />
      <SettingRow k="smtp.from" />
      <Row label={t("settings.smtp.password")} hint={hasPwd ? t("settings.smtp.passwordStored") : t("settings.smtp.passwordMissing")} stacked>
        <form
          className="flex w-full max-w-md items-end gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (password) savePwd();
          }}
        >
          <div className="flex-1">
            <Input
              label={t("settings.smtp.passwordField")}
              type="password"
              autoComplete="new-password"
              value={password}
              placeholder={hasPwd ? "••••••••••••••••" : ""}
              onChange={(e) => setPassword(e.target.value)}
            />
          </div>
          <Button type="submit" disabled={!password}>{t("common.save")}</Button>
          {hasPwd && (
            <Button variant="ghost" onClick={delPwd} aria-label={t("settings.smtp.passwordDelete")} title={t("settings.smtp.passwordDelete")}>
              <Trash2 size={14} />
            </Button>
          )}
        </form>
      </Row>
      <div className="px-4 py-3">
        <details className="text-sm text-zinc-600 dark:text-zinc-400">
          <summary className="cursor-pointer font-medium text-zinc-800 dark:text-zinc-200">{t("settings.smtp.gmailHelpTitle")}</summary>
          <ol className="mt-2 list-decimal space-y-1 pl-5">
            {[1, 2, 3, 4].map((i) => (
              <li key={i}>{t(`settings.smtp.gmailStep${i}`)}</li>
            ))}
          </ol>
        </details>
      </div>
      <Row label={t("settings.smtp.test")} hint={t("settings.smtp.testHint")}>
        <Button onClick={test} disabled={testing}>{testing ? t("digest.sending") : t("settings.smtp.test")}</Button>
      </Row>
    </>
  );
}

/** Liste de cases a cocher pour `digest.sections`. */
function SectionsChecklist() {
  const { t } = useTranslation();
  const { data: schema } = useSchema();
  const { value } = useSettingEntries();
  const save = useSaveSetting();
  const def = schema?.settings.find((d) => d.key === "digest.sections");
  const all = def?.kind.type === "str_list" ? def.kind.allowed : [];
  const current = value<string[]>("digest.sections", all);
  return (
    <Row label={t("settings.digest.sections")} hint={t("settings.digest.sectionsHint")} stacked>
      <fieldset className="grid w-full gap-2 sm:grid-cols-2">
        <legend className="sr-only">{t("settings.digest.sections")}</legend>
        {all.map((s) => (
          <Checkbox
            key={s}
            label={t(`settings.digest.section.${s}`)}
            checked={current.includes(s)}
            onChange={(e) => save.mutate({ key: "digest.sections", value: all.filter((x) => (x === s ? e.target.checked : current.includes(x))) })}
          />
        ))}
      </fieldset>
    </Row>
  );
}

/** `digest.projects` : liste vide = tous les projets. */
function ProjectsChecklist() {
  const { t } = useTranslation();
  const { value } = useSettingEntries();
  const save = useSaveSetting();
  const { data: projects = [] } = useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });
  const selected = value<string[]>("digest.projects", []);
  const ids = projects.map((p) => p.id);
  const included = (id: string) => selected.length === 0 || selected.includes(id);
  const toggle = (id: string, on: boolean) => {
    const base = selected.length === 0 ? ids : selected;
    const next = on ? [...new Set([...base, id])] : base.filter((x) => x !== id);
    if (next.length === 0) return; // au moins un projet
    save.mutate({ key: "digest.projects", value: next.length === ids.length ? [] : next });
  };
  return (
    <Row label={t("settings.digest.projects")} hint={t("settings.digest.projectsHint")} stacked>
      <fieldset className="grid w-full gap-2 sm:grid-cols-2">
        <legend className="sr-only">{t("settings.digest.projects")}</legend>
        {projects.map((p) => (
          <Checkbox key={p.id} label={p.name} checked={included(p.id)} onChange={(e) => toggle(p.id, e.target.checked)} />
        ))}
      </fieldset>
    </Row>
  );
}

export function NotificationsSection() {
  const { t } = useTranslation();
  return (
    <>
      <Section title={t("settings.smtp.title")} description={t("settings.smtp.hint")}>
        <SmtpForm />
      </Section>
      <Section title={t("settings.digest.title")} description={t("settings.digest.hint")}>
        <FlagRow flag="digest.enabled" label={t("settings.digest.enabled")} />
        <SettingRow k="digest.recipient" />
        <SettingRow k="digest.time" />
        <SettingRow k="digest.skip_if_empty" />
        <SettingRow k="digest.catchup_until" />
        <SectionsChecklist />
        <ProjectsChecklist />
      </Section>
      <Section title={t("digest.previewSection")}>
        <DigestPreviewAndSend />
      </Section>
      <Section title={t("digest.logTitle")} description={t("digest.logHint")}>
        <DigestLog />
      </Section>
      <Section title={t("settings.toasts.title")} description={t("settings.toasts.hint")}>
        <FlagRow flag="notifications.toasts" label={t("settings.toasts.enabled")} />
        <SettingRow k="notifications.dnd_enabled" />
        <SettingRow k="notifications.dnd_start" />
        <SettingRow k="notifications.dnd_end" />
      </Section>
    </>
  );
}
