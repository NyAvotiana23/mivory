import { useCallback, useEffect, useState } from "react";
import clsx from "clsx";
import { useNavigate } from "react-router";
import { useTranslation } from "react-i18next";
import { EVT, useTauriEvent, type ToastEvent } from "../../lib/events";
import { errMsg } from "../../lib/api";

/** Bouton affiche dans le toast (ex. « Annuler » apres une suppression). */
export interface ToastAction { label: string; run: () => void }
type Shown = ToastEvent & { action?: ToastAction };
type Item = Shown & { id: number };
const listeners = new Set<(t: Shown) => void>();

/** Toast local (en plus des evenements `toast://show` emis par le backend). */
export function toast(kind: ToastEvent["kind"], message: string, note_id?: string, action?: ToastAction) {
  listeners.forEach((l) => l({ kind, message, note_id, action }));
}

/** Raccourci pour les `onError` des mutations. */
export const toastError = (e: unknown) => toast("error", errMsg(e));

const tone: Record<ToastEvent["kind"], string> = {
  info: "bg-ink-3",
  success: "bg-emerald-500",
  warning: "bg-amber-500",
  error: "bg-red-500",
};

let seq = 0;

/** A monter une fois dans la fenetre principale (hors du Router si `useNavigate` indisponible : voir App). */
export function ToastContainer() {
  const [items, setItems] = useState<Item[]>([]);
  const navigate = useNavigate();
  const { t } = useTranslation();

  const dismiss = useCallback((id: number) => setItems((x) => x.filter((i) => i.id !== id)), []);
  const push = useCallback((t: Shown) => {
    const id = ++seq;
    setItems((x) => [...x.slice(-3), { ...t, id }]);
    // Un toast avec action reste plus longtemps : il faut le temps de cliquer.
    setTimeout(() => dismiss(id), t.kind === "error" || t.action ? 8000 : 4000);
  }, [dismiss]);

  useEffect(() => {
    listeners.add(push);
    return () => void listeners.delete(push);
  }, [push]);
  useTauriEvent<ToastEvent>(EVT.toast, push);

  return (
    <div className="pointer-events-none fixed right-4 bottom-4 z-50 flex w-80 flex-col gap-2" aria-live="polite">
      {items.map((i) => (
        <div
          key={i.id}
          role={i.kind === "error" ? "alert" : "status"}
          className="pointer-events-auto flex gap-2.5 rounded-lg border border-line bg-surface p-3 text-sm shadow-md"
        >
          <span aria-hidden className={clsx("mt-1.5 size-2 shrink-0 rounded-full", tone[i.kind])} />
          <div className="min-w-0 flex-1">
            <p>{i.message}</p>
          {i.note_id && (
            <button type="button" className="mt-1 text-xs font-medium text-accent hover:underline" onClick={() => navigate(`/notes/${i.note_id}`)}>
              {t("notes.openNote")}
            </button>
          )}
          </div>
          {i.action && (
            <button
              type="button"
              className="shrink-0 self-start rounded-md px-2 py-0.5 text-xs font-medium text-accent hover:bg-accent-soft"
              onClick={() => {
                i.action!.run();
                dismiss(i.id);
              }}
            >
              {i.action.label}
            </button>
          )}
        </div>
      ))}
    </div>
  );
}
