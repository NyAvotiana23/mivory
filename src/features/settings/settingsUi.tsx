// Briques communes des Parametres : acces aux valeurs, sauvegarde avec toast, ligne, section, interrupteur,
// champ generique pilote par `settings_schema`.
import { lazy, Suspense, useEffect, useState } from "react";
import type { ComponentType, LazyExoticComponent, ReactNode } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import clsx from "clsx";
import { RotateCcw } from "lucide-react";
import { api } from "../../lib/api";
import type { SettingDef, SettingEntry } from "../../lib/api";
import { Card, Select, fieldClass, toast, toastError } from "../../components/ui";
import { q } from "../../lib/queries";

export function useSchema() {
  return useQuery(q.settings.schema());
}

export function useSettingEntries() {
  const query = useQuery(q.settings.all());
  const map = new Map<string, SettingEntry>((query.data ?? []).map((e) => [e.key, e]));
  return { ...query, map, value: <T,>(key: string, fallback: T) => (map.get(key)?.value ?? fallback) as T };
}

/** Enregistre un parametre ; toast succes/erreur (l'erreur du backend sert de validation). */
export function useSaveSetting() {
  const qc = useQueryClient();
  const { t } = useTranslation();
  return useMutation({
    mutationFn: ({ key, value }: { key: string; value: unknown }) => api.settings.set(key, value),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["settings"] });
      toast("success", t("settings.saved"));
    },
    onError: toastError,
  });
}

export function useFlags() {
  const qc = useQueryClient();
  const query = useQuery(q.settings.flags());
  const set = useMutation({
    mutationFn: ({ key, enabled }: { key: string; enabled: boolean }) => api.flags.set(key, enabled),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["settings"] }),
    onError: toastError,
  });
  const reset = useMutation({
    mutationFn: (key: string) => api.flags.reset(key),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["settings"] }),
    onError: toastError,
  });
  return { flags: query.data ?? [], flag: (key: string) => query.data?.find((f) => f.key === key)?.enabled ?? false, set, reset };
}

export function Section({ title, description, children }: { title: string; description?: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <div>
        <h2 className="text-sm font-medium">{title}</h2>
        {description && <p className="mt-0.5 text-sm text-ink-3">{description}</p>}
      </div>
      <Card className="divide-y divide-line p-0">{children}</Card>
    </section>
  );
}

export function Row({ label, hint, children, stacked }: { label: string; hint?: ReactNode; children?: ReactNode; stacked?: boolean }) {
  return (
    <div className={clsx("flex gap-4 px-4 py-3", stacked ? "flex-col" : "flex-col sm:flex-row sm:items-center sm:justify-between")}>
      <div className="min-w-0 sm:max-w-md">
        <div className="text-sm font-medium">{label}</div>
        {hint && <div className="mt-0.5 text-xs text-ink-3">{hint}</div>}
      </div>
      {children && <div className={clsx("flex shrink-0 items-center gap-2", stacked && "w-full")}>{children}</div>}
    </div>
  );
}

export function Switch({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={clsx(
        "relative h-5 w-9 shrink-0 rounded-full transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent disabled:opacity-50",
        checked ? "bg-accent" : "bg-line-strong",
      )}
    >
      <span className={clsx("absolute top-0.5 left-0.5 size-4 rounded-full bg-white transition-transform", checked && "translate-x-4")} />
    </button>
  );
}

export function ResetButton({ onClick }: { onClick: () => void }) {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      onClick={onClick}
      title={t("settings.reset")}
      aria-label={t("settings.reset")}
      className="rounded-md p-1 text-ink-3 hover:bg-hover hover:text-ink focus-visible:outline-2 focus-visible:outline-accent"
    >
      <RotateCcw size={14} />
    </button>
  );
}

/** Libelle/aide d'une cle : `settings.k.<cle avec . -> _>.label|hint`, a defaut la cle brute. */
function useKeyText(key: string) {
  const { t, i18n } = useTranslation();
  const base = `settings.k.${key.replace(/\./g, "_")}`;
  return {
    label: i18n.exists(`${base}.label`) ? t(`${base}.label`) : key,
    hint: i18n.exists(`${base}.hint`) ? t(`${base}.hint`) : undefined,
    enumLabel: (v: string) => (i18n.exists(`${base}.values.${v}`) ? t(`${base}.values.${v}`) : v),
  };
}

function Control({ def, entry, onSave, disabled }: { def: SettingDef; entry: SettingEntry; onSave: (v: unknown) => void; disabled?: boolean }) {
  const kind = def.kind;
  const { label, enumLabel } = useKeyText(def.key);
  const server = entry.value;
  const [draft, setDraft] = useState<string>(String(server ?? ""));
  useEffect(() => setDraft(String(server ?? "")), [server]);

  switch (kind.type) {
    case "bool":
      return <Switch checked={server === true} onChange={onSave} label={label} disabled={disabled} />;
    case "enum":
      return (
        <div className="w-44">
          <Select aria-label={label} value={String(server)} onChange={(e) => onSave(e.target.value)} disabled={disabled}>
            {kind.values.map((v) => (
              <option key={v} value={v}>{enumLabel(v)}</option>
            ))}
          </Select>
        </div>
      );
    case "float":
      return (
        <input
          type="range" aria-label={label} className="w-44 accent-accent"
          min={kind.min} max={kind.max} step={0.05} value={Number(server)} disabled={disabled}
          onChange={(e) => setDraft(e.target.value)}
          onPointerUp={() => onSave(Number(draft))}
          onKeyUp={() => onSave(Number(draft))}
        />
      );
    default: {
      const commit = () => {
        if (draft === String(server ?? "")) return;
        onSave(kind.type === "int" ? Number(draft) : draft);
      };
      return (
        <div className={kind.type === "int" ? "w-28" : kind.type === "time" ? "w-32" : "w-64"}>
        <input
          aria-label={label}
          className={fieldClass}
          type={kind.type === "int" ? "number" : kind.type === "time" ? "time" : kind.type === "email" ? "email" : "text"}
          min={kind.type === "int" ? kind.min : undefined}
          max={kind.type === "int" ? kind.max : undefined}
          value={draft}
          disabled={disabled}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === "Enter" && commit()}
        />
        </div>
      );
    }
  }
}

/** Ligne de parametre generique (type, bornes, defaut venant du schema). */
export function SettingRow({ k, disabled }: { k: string; disabled?: boolean }) {
  const { data: schema } = useSchema();
  const { map } = useSettingEntries();
  const save = useSaveSetting();
  const reset = useMutation({ mutationFn: () => api.settings.reset(k) });
  const qc = useQueryClient();
  const { label, hint } = useKeyText(k);
  const def = schema?.settings.find((d) => d.key === k);
  const entry = map.get(k);
  if (!def || !entry) return null;
  return (
    <Row label={label} hint={hint}>
      {!entry.is_default && (
        <ResetButton onClick={() => reset.mutate(undefined, { onSuccess: () => qc.invalidateQueries({ queryKey: ["settings"] }) })} />
      )}
      <Control def={def} entry={entry} disabled={disabled} onSave={(value) => save.mutate({ key: k, value })} />
    </Row>
  );
}

/** Ligne pour un feature flag (booleen) avec libelle propre. */
export function FlagRow({ flag, label, hint }: { flag: string; label: string; hint?: string }) {
  const { flag: get, set } = useFlags();
  return (
    <Row label={label} hint={hint}>
      <Switch checked={get(flag)} onChange={(enabled) => set.mutate({ key: flag, enabled })} label={label} />
    </Row>
  );
}

// ---- Composants fournis par d'autres chantiers : montes s'ils existent, sinon `fallback`. ----
// import.meta.glob ne liste que les fichiers presents : aucune erreur de build s'ils sont absents.
const plugged = import.meta.glob<Record<string, unknown>>("./{CaptureSettings,AiSettings,PrivacyPanel}.tsx");
const cache: Record<string, LazyExoticComponent<ComponentType>> = {};

export function hasPlugged(name: string): boolean {
  return `./${name}.tsx` in plugged;
}

export function Plugged({ name, fallback = null }: { name: string; fallback?: ReactNode }) {
  const loader = plugged[`./${name}.tsx`];
  if (!loader) return <>{fallback}</>;
  cache[name] ??= lazy(async () => {
    const m = await loader();
    return { default: (m.default ?? m[name]) as ComponentType };
  });
  const C = cache[name];
  return (
    <Suspense fallback={null}>
      <C />
    </Suspense>
  );
}
