import { useCallback, useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Mic, RotateCcw } from "lucide-react";
import { api, captureApi } from "../../lib/api";
import { useTauriEvent } from "../../lib/events";
import { useSetting } from "../../lib/theme";
import { Button, Checkbox, Input, Select } from "../../components/ui";

const HOTKEYS = ["voice_toggle", "text_note", "toggle_widget", "open_app"] as const;

/** Touche physique -> nom attendu par le backend (global-hotkey). */
function keyName(e: KeyboardEvent): string | null {
  const c = e.code;
  if (c.startsWith("Key")) return c.slice(3);
  if (c.startsWith("Digit")) return c.slice(5);
  if (/^F\d{1,2}$/.test(c)) return c;
  if (c.startsWith("Arrow")) return c.slice(5);
  if (["Space", "Enter", "Tab", "Backspace", "Delete", "Home", "End", "PageUp", "PageDown", "Insert"].includes(c)) return c;
  return null;
}

/** Enregistreur de raccourci : validation (reserve, doublon, conflit Windows) puis application immediate. */
function HotkeyField({ name }: { name: (typeof HOTKEYS)[number] }) {
  const { t } = useTranslation();
  const key = `hotkey.${name}`;
  const current = useSetting<string>(key, "");
  const [listening, setListening] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  const apply = useCallback(
    async (combo: string) => {
      try {
        const norm = await captureApi.validateHotkey(combo, key);
        await api.settings.set(key, norm);
        setMsg({ ok: true, text: t("capture.hotkeyApplied", { combo: norm }) });
      } catch (e) {
        setMsg({ ok: false, text: String(e) });
      }
    },
    [key, t],
  );

  useEffect(() => {
    if (!listening) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") return setListening(false);
      const k = keyName(e);
      if (!k) return; // modificateur seul ou touche non prise en charge : on attend
      const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Super"].filter(Boolean);
      setListening(false);
      if (mods.length === 0) return setMsg({ ok: false, text: t("capture.needModifier") });
      void apply([...mods, k].join("+"));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [listening, apply, t]);

  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center gap-2">
        <span className="min-w-0 flex-1 text-sm">{t(`capture.hk.${name}`)}</span>
        <kbd className="rounded-md border border-zinc-300 bg-zinc-50 px-2 py-1 font-mono text-xs dark:border-zinc-700 dark:bg-zinc-800">
          {listening ? t("capture.pressKeys") : current}
        </kbd>
        <Button size="sm" onClick={() => { setMsg(null); setListening((v) => !v); }} aria-pressed={listening}>
          {listening ? t("capture.cancel") : t("capture.change")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          aria-label={t("capture.resetHotkey")}
          title={t("capture.resetHotkey")}
          onClick={async () => {
            try {
              await api.settings.reset(key);
              setMsg({ ok: true, text: t("capture.hotkeyReset") });
            } catch (e) {
              setMsg({ ok: false, text: String(e) });
            }
          }}
        >
          <RotateCcw className="size-3.5" aria-hidden />
        </Button>
      </div>
      {msg && (
        <p role={msg.ok ? "status" : "alert"} className={msg.ok ? "text-xs text-emerald-700 dark:text-emerald-400" : "text-xs text-amber-700 dark:text-amber-300"}>
          {msg.text}
        </p>
      )}
    </div>
  );
}

/** Test de niveau du micro choisi (reutilisable : onboarding). Le micro n'est ouvert que pendant le test. */
export function MicTest() {
  const { t } = useTranslation();
  const device = useSetting<string>("capture.mic_device", "");
  const [on, setOn] = useState(false);
  const [level, setLevel] = useState(0);
  const [error, setError] = useState("");

  useTauriEvent<{ level: number }>("audio://level", (p) => setLevel(p.level));

  const stop = useCallback(() => {
    setOn(false);
    setLevel(0);
    captureApi.levelTestStop().catch(() => {});
  }, []);
  const start = useCallback(async () => {
    setError("");
    try {
      await captureApi.levelTestStart();
      setOn(true);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => () => void captureApi.levelTestStop().catch(() => {}), []);
  // Changer de micro pendant le test : on redemarre sur le nouveau.
  useEffect(() => {
    if (!on) return;
    captureApi.levelTestStop().then(() => captureApi.levelTestStart()).catch((e) => { setError(String(e)); setOn(false); });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [device]);

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center gap-3">
        <Button size="sm" onClick={on ? stop : start}>
          <Mic className="size-3.5" aria-hidden />
          {on ? t("capture.micTestStop") : t("capture.micTestStart")}
        </Button>
        <div
          role="meter"
          aria-label={t("capture.micLevel")}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(level * 100)}
          className="h-2 flex-1 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800"
        >
          <div className="h-full rounded-full bg-indigo-500 transition-[width] duration-75" style={{ width: `${Math.round(level * 100)}%` }} />
        </div>
      </div>
      <p className="text-xs text-zinc-500 dark:text-zinc-400">{on ? t("capture.micTestHint") : t("capture.micTestIdle")}</p>
      {error && <p role="alert" className="text-xs text-amber-700 dark:text-amber-300">{error}</p>}
    </div>
  );
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <h3 className="text-sm font-semibold">{title}</h3>
      {children}
    </section>
  );
}

/** Reglages « Capture et raccourcis » : raccourcis, micro, duree max, sons, widget, langue. */
export function CaptureSettings() {
  const { t } = useTranslation();
  const mic = useSetting<string>("capture.mic_device", "");
  const maxMin = useSetting<number>("capture.max_duration_min", 15);
  const sounds = useSetting<boolean>("capture.sounds", true);
  const autoExpand = useSetting<boolean>("capture.auto_expand_widget", true);
  const resetProject = useSetting<boolean>("capture.reset_project_after_note", false);
  const lang = useSetting<string>("capture.forced_language", "auto");
  const [max, setMax] = useState(String(maxMin));
  const [err, setErr] = useState("");
  useEffect(() => setMax(String(maxMin)), [maxMin]);

  const { data: devices = [], refetch } = useQuery({ queryKey: ["audio", "devices"], queryFn: captureApi.listDevices, staleTime: 0 });
  const set = (k: string, v: unknown) => api.settings.set(k, v).then(() => setErr(""), (e) => setErr(String(e)));

  return (
    <div className="flex flex-col gap-6">
      <Section title={t("capture.hotkeys")}>
        <p className="text-xs text-zinc-500 dark:text-zinc-400">{t("capture.hotkeysHint")}</p>
        {HOTKEYS.map((h) => <HotkeyField key={h} name={h} />)}
      </Section>

      <Section title={t("capture.micSection")}>
        <div className="flex items-end gap-2">
          <div className="min-w-0 flex-1">
            <Select label={t("capture.mic")} value={mic} onChange={(e) => void set("capture.mic_device", e.target.value)}>
              <option value="">{t("capture.micDefault")}</option>
              {mic && !devices.some((d) => d.name === mic) && <option value={mic}>{mic} ({t("capture.micMissing")})</option>}
              {devices.map((d) => (
                <option key={d.name} value={d.name}>{d.name}{d.is_default ? ` (${t("capture.systemDefault")})` : ""}</option>
              ))}
            </Select>
          </div>
          <Button size="md" onClick={() => void refetch()}>{t("capture.refresh")}</Button>
        </div>
        <MicTest />
      </Section>

      <Section title={t("capture.behaviour")}>
        <div className="w-48">
          <Input
            label={t("capture.maxDuration")}
            type="number"
            min={1}
            max={120}
            value={max}
            onChange={(e) => setMax(e.target.value)}
            onBlur={() => {
              const n = Math.round(Number(max));
              if (n >= 1 && n <= 120) void set("capture.max_duration_min", n);
              else { setMax(String(maxMin)); setErr(t("capture.maxDurationRange")); }
            }}
          />
        </div>
        <div className="w-64">
          <Select label={t("capture.forcedLanguage")} value={lang} onChange={(e) => void set("capture.forced_language", e.target.value)}>
            <option value="auto">{t("capture.langAuto")}</option>
            <option value="fr">Français</option>
            <option value="mg">Malagasy</option>
            <option value="en">English</option>
          </Select>
        </div>
        <Checkbox label={t("capture.sounds")} checked={sounds} onChange={(e) => void set("capture.sounds", e.target.checked)} />
        <Checkbox label={t("capture.autoExpand")} checked={autoExpand} onChange={(e) => void set("capture.auto_expand_widget", e.target.checked)} />
        <Checkbox label={t("capture.resetProject")} checked={resetProject} onChange={(e) => void set("capture.reset_project_after_note", e.target.checked)} />
        {err && <p role="alert" className="text-xs text-amber-700 dark:text-amber-300">{err}</p>}
      </Section>
    </div>
  );
}

export default CaptureSettings;
