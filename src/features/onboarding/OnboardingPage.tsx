// Assistant de premier lancement (PRD 14.2) : langues, micro, IA, raccourcis, projet par defaut, e-mail (facultatif).
import { lazy, Suspense, useMemo, useState } from "react";
import type { ComponentType } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { invoke } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Check, CheckCircle2, XCircle } from "lucide-react";
import clsx from "clsx";
import { api } from "../../lib/api";
import { Button, Card, Input, toast } from "../../components/ui";
import { SettingRow, errMsg, useSettingEntries } from "../settings/settingsUi";
import { SmtpForm } from "../settings/NotificationsSettings";

const STEPS = ["languages", "mic", "ai", "hotkeys", "project", "email"] as const;
type Step = (typeof STEPS)[number];

// Test du micro fourni par le chantier capture (export `MicTest` de CaptureSettings.tsx), s'il existe.
const capture = import.meta.glob<Record<string, unknown>>("../settings/CaptureSettings.tsx");
const MicTest: React.LazyExoticComponent<ComponentType> | null = capture["../settings/CaptureSettings.tsx"]
  ? lazy(async () => {
      const m = await capture["../settings/CaptureSettings.tsx"]();
      return { default: (m.MicTest ?? (() => null)) as ComponentType };
    })
  : null;

export default function OnboardingPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const qc = useQueryClient();
  const [i, setI] = useState(0);
  const step: Step = STEPS[i];
  const last = i === STEPS.length - 1;
  const [projectName, setProjectName] = useState<string | null>(null);
  const [finishing, setFinishing] = useState(false);
  const { data: project } = useQuery({ queryKey: ["projects", "default"], queryFn: api.projects.getDefault });

  const finish = async () => {
    setFinishing(true);
    try {
      const name = (projectName ?? "").trim();
      if (project && name && name !== project.name) await api.projects.update(project.id, { name });
      await api.settings.set("widget.visible", true);
      await api.settings.set("onboarding.done", true);
      qc.invalidateQueries({ queryKey: ["settings"] });
      qc.invalidateQueries({ queryKey: ["projects"] });
      // Le widget apparait des la fin de l'assistant.
      (await WebviewWindow.getByLabel("widget"))?.show().catch(() => {});
      navigate("/today", { replace: true });
    } catch (e) {
      toast("error", errMsg(e));
      setFinishing(false);
    }
  };

  const Content = {
    languages: <LanguagesStep />,
    mic: <MicStep />,
    ai: <AiStep />,
    hotkeys: <HotkeysStep />,
    project: <ProjectStep name={projectName ?? project?.name ?? ""} onChange={setProjectName} />,
    email: <EmailStep />,
  }[step];

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-6 p-6 py-10">
      <header>
        <p className="text-xs font-semibold tracking-wide text-indigo-600 uppercase dark:text-indigo-400">{t("onboarding.welcome")}</p>
        <h1 className="mt-1 text-2xl font-semibold">{t(`onboarding.${step}.title`)}</h1>
        <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">{t(`onboarding.${step}.intro`)}</p>
      </header>

      <ol className="flex items-center gap-2" aria-label={t("onboarding.progress")}>
        {STEPS.map((s, n) => (
          <li key={s} className="flex flex-1 items-center gap-2" aria-current={n === i ? "step" : undefined}>
            <span
              className={clsx(
                "flex size-6 shrink-0 items-center justify-center rounded-full text-xs font-medium",
                n < i && "bg-indigo-600 text-white",
                n === i && "bg-indigo-100 text-indigo-800 ring-2 ring-indigo-500 dark:bg-indigo-950 dark:text-indigo-200",
                n > i && "bg-zinc-100 text-zinc-500 dark:bg-zinc-800",
              )}
            >
              {n < i ? <Check size={12} aria-label={t("onboarding.done")} /> : n + 1}
            </span>
            {n < STEPS.length - 1 && <span className={clsx("h-px flex-1", n < i ? "bg-indigo-500" : "bg-zinc-200 dark:bg-zinc-800")} />}
          </li>
        ))}
      </ol>

      <Card className="p-0">
        <div className="divide-y divide-zinc-100 dark:divide-zinc-800">{Content}</div>
      </Card>

      <footer className="flex items-center justify-between">
        <Button variant="ghost" onClick={() => setI(i - 1)} disabled={i === 0}>{t("onboarding.back")}</Button>
        <div className="flex gap-2">
          {(step === "ai" || step === "mic") && (
            <Button variant="ghost" onClick={() => setI(i + 1)}>{t("onboarding.skip")}</Button>
          )}
          {last ? (
            <Button variant="primary" onClick={finish} disabled={finishing}>{finishing ? t("common.loading") : t("onboarding.finish")}</Button>
          ) : (
            <Button variant="primary" onClick={() => setI(i + 1)}>{t("onboarding.next")}</Button>
          )}
        </div>
      </footer>
    </div>
  );
}

function LanguagesStep() {
  return (
    <>
      <SettingRow k="app.ui_language" />
      <SettingRow k="ai.analysis_language" />
    </>
  );
}

function MicStep() {
  const { t } = useTranslation();
  return (
    <div className="px-4 py-4">
      {MicTest ? (
        <Suspense fallback={null}>
          <MicTest />
        </Suspense>
      ) : (
        <p className="text-sm text-zinc-500">{t("onboarding.mic.later")}</p>
      )}
    </div>
  );
}

type TestResult = { ok: boolean; message: string };

/** Teste un profil IA via la commande du chantier IA (`ai_profile_test`). */
async function testProfile(id: string): Promise<TestResult> {
  try {
    await invoke("ai_profile_test", { id });
    return { ok: true, message: "" };
  } catch (e) {
    return { ok: false, message: errMsg(e) };
  }
}

function AiStep() {
  const { t } = useTranslation();
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [results, setResults] = useState<{ stt: TestResult; llm: TestResult } | null>(null);
  const { data: hasToken } = useQuery({ queryKey: ["settings", "secret", "hf_token"], queryFn: () => api.secrets.has("hf_token") });
  const qc = useQueryClient();

  const run = async () => {
    setBusy(true);
    try {
      if (token.trim()) {
        await api.secrets.set("hf_token", token.trim());
        setToken("");
        qc.invalidateQueries({ queryKey: ["settings", "secret"] });
      }
      const [stt, llm] = await Promise.all([testProfile("stt-default"), testProfile("llm-default")]);
      setResults({ stt, llm });
    } catch (e) {
      toast("error", errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-4 px-4 py-4">
      <ol className="list-decimal space-y-1 pl-5 text-sm text-zinc-600 dark:text-zinc-400">
        <li>
          {t("onboarding.ai.step1")}{" "}
          <button
            type="button"
            className="font-medium text-indigo-600 underline dark:text-indigo-400"
            onClick={() => openUrl("https://huggingface.co/settings/tokens").catch(() => {})}
          >
            huggingface.co/settings/tokens
          </button>
        </li>
        <li>{t("onboarding.ai.step2")}</li>
      </ol>
      <Input
        label={t("onboarding.ai.token")}
        type="password"
        autoComplete="off"
        placeholder={hasToken ? "hf_••••••••••••" : "hf_…"}
        value={token}
        onChange={(e) => setToken(e.target.value)}
      />
      <div>
        <Button variant="primary" onClick={run} disabled={busy || (!token.trim() && !hasToken)}>
          {busy ? t("onboarding.ai.testing") : t("onboarding.ai.test")}
        </Button>
      </div>
      {results && (
        <ul className="flex flex-col gap-1.5 text-sm" aria-live="polite">
          {(["stt", "llm"] as const).map((k) => (
            <li key={k} className="flex items-start gap-2">
              {results[k].ok ? <CheckCircle2 size={16} className="mt-0.5 text-emerald-600" aria-hidden /> : <XCircle size={16} className="mt-0.5 text-red-600" aria-hidden />}
              <span>
                <span className="font-medium">{t(`onboarding.ai.${k}`)}</span>{" "}
                {results[k].ok ? t("onboarding.ai.ok") : <span className="text-red-700 dark:text-red-400">{results[k].message}</span>}
              </span>
            </li>
          ))}
        </ul>
      )}
      <p className="text-xs text-zinc-500">{t("onboarding.ai.privacy")}</p>
    </div>
  );
}

function Kbd({ children }: { children: string }) {
  return (
    <span className="flex gap-1">
      {children.split("+").map((k) => (
        <kbd key={k} className="rounded-md border border-zinc-300 bg-zinc-50 px-1.5 py-0.5 font-mono text-xs dark:border-zinc-700 dark:bg-zinc-800">{k}</kbd>
      ))}
    </span>
  );
}

function HotkeysStep() {
  const { t } = useTranslation();
  const { value } = useSettingEntries();
  const rows = useMemo(
    () => [
      ["hotkey.voice_toggle", "Ctrl+Alt+N", t("onboarding.hotkeys.voice")],
      ["hotkey.text_note", "Ctrl+Alt+T", t("onboarding.hotkeys.text")],
      ["hotkey.toggle_widget", "Ctrl+Alt+W", t("onboarding.hotkeys.widget")],
      ["hotkey.open_app", "Ctrl+Alt+P", t("onboarding.hotkeys.app")],
    ],
    [t],
  );
  return (
    <>
      {rows.map(([key, def, label]) => (
        <div key={key} className="flex items-center justify-between px-4 py-3 text-sm">
          <span>{label}</span>
          <Kbd>{value<string>(key, def)}</Kbd>
        </div>
      ))}
      <p className="px-4 py-3 text-xs text-zinc-500">{t("onboarding.hotkeys.change")}</p>
    </>
  );
}

function ProjectStep({ name, onChange }: { name: string; onChange: (v: string) => void }) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col gap-2 px-4 py-4">
      <Input label={t("onboarding.project.name")} value={name} maxLength={80} onChange={(e) => onChange(e.target.value)} />
      <p className="text-xs text-zinc-500">{t("onboarding.project.hint")}</p>
    </div>
  );
}

function EmailStep() {
  return (
    <>
      <SmtpForm />
      <SettingRow k="digest.recipient" />
    </>
  );
}
