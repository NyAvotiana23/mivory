import { useCallback, useEffect, useState } from "react";
import clsx from "clsx";
import { useNavigate } from "react-router";
import { EVT, useTauriEvent, type ToastEvent } from "../../lib/events";

type Item = ToastEvent & { id: number };
const listeners = new Set<(t: ToastEvent) => void>();

/** Toast local (en plus des evenements `toast://show` emis par le backend). */
export function toast(kind: ToastEvent["kind"], message: string, note_id?: string) {
  listeners.forEach((l) => l({ kind, message, note_id }));
}

const tone: Record<ToastEvent["kind"], string> = {
  info: "bg-zinc-400",
  success: "bg-emerald-500",
  warning: "bg-amber-500",
  error: "bg-red-500",
};

let seq = 0;

/** A monter une fois dans la fenetre principale (hors du Router si `useNavigate` indisponible : voir App). */
export function ToastContainer() {
  const [items, setItems] = useState<Item[]>([]);
  const navigate = useNavigate();

  const push = useCallback((t: ToastEvent) => {
    const id = ++seq;
    setItems((x) => [...x.slice(-3), { ...t, id }]);
    setTimeout(() => setItems((x) => x.filter((i) => i.id !== id)), t.kind === "error" ? 8000 : 4000);
  }, []);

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
          className="pointer-events-auto flex gap-2.5 rounded-lg border border-zinc-200 bg-white p-3 text-sm shadow-md dark:border-zinc-800 dark:bg-zinc-900"
        >
          <span aria-hidden className={clsx("mt-1.5 size-2 shrink-0 rounded-full", tone[i.kind])} />
          <div>
          <p>{i.message}</p>
          {i.note_id && (
            <button className="mt-1 text-xs font-medium text-indigo-600 underline dark:text-indigo-400" onClick={() => navigate(`/notes/${i.note_id}`)}>
              →
            </button>
          )}
          </div>
        </div>
      ))}
    </div>
  );
}
