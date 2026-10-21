// Parametres IA : profils (F-AI-08/10/11), profils actifs, STT par langue, dictionnaire (F-AI-14), prompt (F-AI-12).
import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { AI_KINDS, aiApi, api } from "../../lib/api";
import type { AiKind, AiProfile, AiStep, AiTestResult } from "../../lib/api";
import { Badge, Button, Dialog, Input, Select, Textarea, toast } from "../../components/ui";
import { Row, Section, errMsg, useSaveSetting, useSettingEntries } from "./settingsUi";

const LANGS = ["fr", "mg", "en"] as const;

/** Valeurs proposees a la creation d'un profil. */
function preset(step: AiStep, kind: AiKind): AiProfile {
  const base = { id: "", step, kind, fallback_profile_id: null };
  switch (kind) {
    case "hf_asr":
      return { ...base, base_url: "https://router.huggingface.co/hf-inference/models", model: "openai/whisper-large-v3", secret_ref: "hf_token",
        params: { timeout_s: 120, return_timestamps: true, language: "auto", chunk_30s: true } };
    case "openai_compatible_stt":
      return { ...base, base_url: "https://api.openai.com/v1", model: "whisper-1", secret_ref: "openai_key", params: { timeout_s: 120, language: "auto" } };
    case "anthropic":
      return { ...base, base_url: null, model: "claude-sonnet-5-5", secret_ref: "anthropic_key", params: { temperature: 0.2, max_tokens: 2000, timeout_s: 60 } };
    default:
      return { ...base, base_url: "https://api.openai.com/v1", model: "", secret_ref: "openai_key",
        params: { temperature: 0.2, max_tokens: 2000, timeout_s: 60, json_mode: true } };
  }
}

function useProfiles() {
  return useQuery({ queryKey: ["settings", "ai-profiles"], queryFn: aiApi.profiles.list });
}

function SecretBadge({ name }: { name: string | null }) {
  const { t } = useTranslation();
  const { data } = useQuery({ queryKey: ["settings", "secret", name], queryFn: () => api.secrets.has(name!), enabled: !!name });
  if (!name) return null;
  return data ? <Badge tone="green">{t("ai.keyConfigured")}</Badge> : <Badge tone="amber">{t("ai.keyMissing")}</Badge>;
}

// ---------- editeur de profil ----------

function ProfileDialog({ initial, profiles, onClose }: { initial: AiProfile | null; profiles: AiProfile[]; onClose: () => void }) {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const isNew = initial?.id === "";
  const [p, setP] = useState<AiProfile | null>(initial);
  const [paramsText, setParamsText] = useState("");
  const [apiKey, setApiKey] = useState("");
  useEffect(() => {
    setP(initial);
    setParamsText(initial ? JSON.stringify(initial.params, null, 2) : "");
    setApiKey("");
  }, [initial]);

  const save = useMutation({
    mutationFn: async () => {
      if (!p) return;
      let params: unknown;
      try {
        params = JSON.parse(paramsText || "{}");
      } catch {
        throw new Error(t("ai.paramsInvalid"));
      }
      if (typeof params !== "object" || params === null || Array.isArray(params)) throw new Error(t("ai.paramsInvalid"));
      const next = { ...p, params: params as Record<string, unknown> };
      if (apiKey.trim()) {
        if (!next.secret_ref?.trim()) throw new Error(t("ai.secretNameRequired"));
        await api.secrets.set(next.secret_ref.trim(), apiKey.trim());
      }
      await (isNew ? aiApi.profiles.create(next) : aiApi.profiles.update(next));
    },
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["settings"] });
      toast("success", t("settings.saved"));
      onClose();
    },
    onError: (e) => toast("error", errMsg(e)),
  });

  const set = (patch: Partial<AiProfile>) => setP((cur) => (cur ? { ...cur, ...patch } : cur));
  const changeKind = (step: AiStep, kind: AiKind) => {
    const n = preset(step, kind);
    set({ step, kind, base_url: n.base_url, model: n.model, secret_ref: n.secret_ref });
    setParamsText(JSON.stringify(n.params, null, 2));
  };

  return (
    <Dialog
      open={!!initial}
      onClose={onClose}
      title={isNew ? t("ai.addProfile") : t("ai.editProfile")}
      footer={
        <>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" disabled={save.isPending || !p?.model.trim()} onClick={() => save.mutate()}>{t("common.save")}</Button>
        </>
      }
    >
      {p && (
        <div className="flex flex-col gap-3">
          {isNew && (
            <Select label={t("ai.step")} value={p.step} onChange={(e) => changeKind(e.target.value as AiStep, AI_KINDS[e.target.value as AiStep][0])}>
              <option value="stt">{t("ai.stepStt")}</option>
              <option value="llm">{t("ai.stepLlm")}</option>
            </Select>
          )}
          <Select label={t("ai.kind")} value={p.kind} disabled={!isNew} onChange={(e) => changeKind(p.step, e.target.value as AiKind)}>
            {AI_KINDS[p.step].map((k) => <option key={k} value={k}>{t(`ai.kinds.${k}`)}</option>)}
          </Select>
          <Input label={t("ai.model")} value={p.model} onChange={(e) => set({ model: e.target.value })} placeholder="provider/model-name" spellCheck={false} />
          <Input label={t("ai.baseUrl")} value={p.base_url ?? ""} onChange={(e) => set({ base_url: e.target.value })} placeholder="https://…" spellCheck={false} />
          <Input label={t("ai.secretName")} value={p.secret_ref ?? ""} onChange={(e) => set({ secret_ref: e.target.value })} spellCheck={false} />
          <div className="flex flex-col gap-1">
            <Input
              label={t("ai.apiKey")} type="password" autoComplete="off" value={apiKey} onChange={(e) => setApiKey(e.target.value)}
              placeholder={t("ai.apiKeyPlaceholder")}
            />
            <div className="flex items-center gap-2 text-xs text-zinc-500"><SecretBadge name={p.secret_ref} /> {t("ai.apiKeyHint")}</div>
          </div>
          <Select label={t("ai.fallback")} value={p.fallback_profile_id ?? ""} onChange={(e) => set({ fallback_profile_id: e.target.value || null })}>
            <option value="">{t("common.none")}</option>
            {profiles.filter((x) => x.step === p.step && x.id !== p.id).map((x) => <option key={x.id} value={x.id}>{x.id} — {x.model}</option>)}
          </Select>
          <Textarea label={t("ai.params")} className="font-mono text-xs" rows={6} value={paramsText} onChange={(e) => setParamsText(e.target.value)} spellCheck={false} />
        </div>
      )}
    </Dialog>
  );
}

// ---------- liste des profils ----------

function ProfileRow({ p, onEdit, onDelete }: { p: AiProfile; onEdit: () => void; onDelete: () => void }) {
  const { t } = useTranslation();
  const [result, setResult] = useState<AiTestResult | null>(null);
  const test = useMutation({
    mutationFn: () => aiApi.profiles.test(p.id),
    onSuccess: setResult,
    onError: (e) => setResult({ ok: false, latency_ms: 0, output: null, error: errMsg(e) }),
  });
  return (
    <div className="flex flex-col gap-2 px-4 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <span className="font-medium">{p.id}</span>
        <Badge tone="accent">{p.step === "stt" ? t("ai.stepStt") : t("ai.stepLlm")}</Badge>
        <Badge>{t(`ai.kinds.${p.kind}`)}</Badge>
        <SecretBadge name={p.secret_ref} />
        <div className="ml-auto flex gap-1.5">
          <Button size="sm" disabled={test.isPending} onClick={() => test.mutate()}>{test.isPending ? t("ai.testing") : t("ai.test")}</Button>
          <Button size="sm" onClick={onEdit}>{t("common.edit")}</Button>
          <Button size="sm" variant="ghost" onClick={onDelete}>{t("common.delete")}</Button>
        </div>
      </div>
      <div className="truncate font-mono text-xs text-zinc-500 dark:text-zinc-400">{p.model}</div>
      {result && (
        <div role="status" className="flex flex-col gap-1 rounded-lg bg-zinc-50 p-2 text-xs dark:bg-zinc-800/60">
          <div className="flex items-center gap-2">
            <Badge tone={result.ok ? "green" : "red"}>{result.ok ? t("ai.testOk") : t("ai.testFail")}</Badge>
            <span>{t("ai.latency", { ms: result.latency_ms })}</span>
          </div>
          <pre className="max-h-32 overflow-auto whitespace-pre-wrap break-words font-mono">{result.ok ? result.output : result.error}</pre>
        </div>
      )}
    </div>
  );
}

function ProfilesSection() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const { data: profiles = [] } = useProfiles();
  const [editing, setEditing] = useState<AiProfile | null>(null);
  const del = useMutation({
    mutationFn: (id: string) => aiApi.profiles.delete(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["settings"] }),
    onError: (e) => toast("error", errMsg(e)),
  });
  return (
    <Section title={t("ai.profiles")} description={t("ai.profilesHint")}>
      {profiles.map((p) => (
        <ProfileRow
          key={p.id} p={p} onEdit={() => setEditing(p)}
          onDelete={() => window.confirm(t("ai.confirmDelete", { id: p.id })) && del.mutate(p.id)}
        />
      ))}
      <div className="flex gap-2 px-4 py-3">
        <Button onClick={() => setEditing(preset("llm", "openai_compatible_chat"))}>{t("ai.addProfile")}</Button>
      </div>
      <ProfileDialog initial={editing} profiles={profiles} onClose={() => setEditing(null)} />
    </Section>
  );
}

// ---------- profils actifs, STT par langue, langue d'analyse ----------

function ActiveSection() {
  const { t } = useTranslation();
  const { data: profiles = [] } = useProfiles();
  const { value } = useSettingEntries();
  const save = useSaveSetting();
  const byLang = value<Record<string, string>>("ai.stt_profile_by_lang", {});
  const opts = (step: AiStep) => profiles.filter((p) => p.step === step).map((p) => <option key={p.id} value={p.id}>{p.id} — {p.model}</option>);
  return (
    <Section title={t("ai.active")} description={t("ai.activeHint")}>
      <Row label={t("ai.activeStt")}>
        <div className="w-64"><Select aria-label={t("ai.activeStt")} value={value("ai.stt_profile", "")} onChange={(e) => save.mutate({ key: "ai.stt_profile", value: e.target.value })}>{opts("stt")}</Select></div>
      </Row>
      <Row label={t("ai.activeLlm")}>
        <div className="w-64"><Select aria-label={t("ai.activeLlm")} value={value("ai.llm_profile", "")} onChange={(e) => save.mutate({ key: "ai.llm_profile", value: e.target.value })}>{opts("llm")}</Select></div>
      </Row>
      {LANGS.map((l) => (
        <Row key={l} label={t("ai.sttForLang", { lang: t(`ai.lang.${l}`) })} hint={l === "mg" ? t("ai.sttForLangHint") : undefined}>
          <div className="w-64">
            <Select
              aria-label={t("ai.sttForLang", { lang: t(`ai.lang.${l}`) })}
              value={byLang[l] ?? ""}
              onChange={(e) => {
                const next = { ...byLang, [l]: e.target.value };
                if (!e.target.value) delete next[l];
                save.mutate({ key: "ai.stt_profile_by_lang", value: next });
              }}
            >
              <option value="">{t("ai.sttDefault")}</option>
              {opts("stt")}
            </Select>
          </div>
        </Row>
      ))}
      <Row label={t("ai.analysisLanguage")} hint={t("ai.analysisLanguageHint")}>
        <div className="w-64">
          <Select aria-label={t("ai.analysisLanguage")} value={value("ai.analysis_language", "fr")} onChange={(e) => save.mutate({ key: "ai.analysis_language", value: e.target.value })}>
            {["fr", "en", "mg", "same_as_note"].map((v) => <option key={v} value={v}>{v === "same_as_note" ? t("ai.lang.same_as_note") : t(`ai.lang.${v}`)}</option>)}
          </Select>
        </div>
      </Row>
    </Section>
  );
}

// ---------- dictionnaire personnel (F-AI-14) ----------

function DictionarySection() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const { data } = useQuery({ queryKey: ["settings", "dictionary"], queryFn: aiApi.dictionary.list });
  const [text, setText] = useState("");
  useEffect(() => setText((data ?? []).join("\n")), [data]);
  const save = useMutation({
    mutationFn: () => aiApi.dictionary.set(text.split("\n")),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["settings", "dictionary"] });
      toast("success", t("settings.saved"));
    },
    onError: (e) => toast("error", errMsg(e)),
  });
  return (
    <Section title={t("ai.dictionary")} description={t("ai.dictionaryHint")}>
      <div className="flex flex-col gap-2 p-4">
        <Textarea aria-label={t("ai.dictionary")} rows={6} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("ai.dictionaryPlaceholder")} spellCheck={false} />
        <div><Button variant="primary" disabled={save.isPending} onClick={() => save.mutate()}>{t("common.save")}</Button></div>
      </div>
    </Section>
  );
}

// ---------- prompt d'analyse (F-AI-12) ----------

function PromptSection() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const { data } = useQuery({ queryKey: ["settings", "ai-prompt"], queryFn: aiApi.prompt.get });
  const [text, setText] = useState("");
  useEffect(() => data && setText(data.content), [data]);
  const done = (info: unknown) => {
    qc.setQueryData(["settings", "ai-prompt"], info);
    toast("success", t("settings.saved"));
  };
  const save = useMutation({ mutationFn: () => aiApi.prompt.set(text), onSuccess: done, onError: (e) => toast("error", errMsg(e)) });
  const reset = useMutation({ mutationFn: aiApi.prompt.reset, onSuccess: done, onError: (e) => toast("error", errMsg(e)) });
  return (
    <Section title={t("ai.prompt")} description={t("ai.promptHint")}>
      <div className="flex flex-col gap-2 p-4">
        <div>{data && <Badge tone={data.is_default ? "neutral" : "accent"}>{data.is_default ? t("ai.promptDefault") : t("ai.promptCustom")}</Badge>}</div>
        <Textarea aria-label={t("ai.prompt")} className="font-mono text-xs" rows={16} value={text} onChange={(e) => setText(e.target.value)} spellCheck={false} />
        <div className="flex gap-2">
          <Button variant="primary" disabled={save.isPending || !text.trim() || text === data?.content} onClick={() => save.mutate()}>{t("common.save")}</Button>
          <Button disabled={reset.isPending || data?.is_default} onClick={() => window.confirm(t("ai.promptResetConfirm")) && reset.mutate()}>{t("ai.promptReset")}</Button>
        </div>
      </div>
    </Section>
  );
}

export function AiSettings() {
  return (
    <>
      <ProfilesSection />
      <ActiveSection />
      <DictionarySection />
      <PromptSection />
    </>
  );
}

export default AiSettings;
