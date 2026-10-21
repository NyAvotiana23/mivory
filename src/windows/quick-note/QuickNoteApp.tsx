import { useCallback, useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { X } from "lucide-react";
import { api, captureApi } from "../../lib/api";
import { useInvalidateOnDataChanged, useTauriEvent } from "../../lib/events";
import { useAppearance, useSetting } from "../../lib/theme";

/** Note texte rapide (F-CAP-11) : seule fenetre qui prend le focus. Ctrl+Entree enregistre, Echap ferme. */
export function QuickNoteApp() {
  const { t } = useTranslation();
  useAppearance();
  useInvalidateOnDataChanged();
  const ref = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("");
  const [projectId, setProjectId] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const selected = useSetting<string>("widget.selected_project_id", "");
  const { data: projects = [] } = useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });
  const defaultId = projects.find((p) => p.id === selected)?.id ?? projects.find((p) => p.is_default)?.id ?? "";

  const reset = useCallback(() => {
    setText("");
    setError("");
    setProjectId("");
    requestAnimationFrame(() => ref.current?.focus());
  }, []);
  useTauriEvent("quick-note://opened", reset);
  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    getCurrentWindow()
      .onFocusChanged(({ payload }) => payload && ref.current?.focus())
      .then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
    };
  }, []);

  const hide = () => getCurrentWindow().hide();
  const dest = projectId || defaultId;

  const save = async () => {
    if (!text.trim() || !dest || busy) return;
    setBusy(true);
    try {
      const note = await api.notes.createText(dest, text);
      await captureApi.notifySaved(dest, note.id);
      setText("");
      await hide();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="flex h-full flex-col overflow-hidden rounded-xl border border-zinc-300 bg-white text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
      onKeyDown={(e) => {
        if (e.key === "Escape") void hide();
        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          void save();
        }
      }}
    >
      <div data-tauri-drag-region className="flex h-9 shrink-0 items-center justify-between border-b border-zinc-200 pr-1.5 pl-3 dark:border-zinc-800">
        <span className="pointer-events-none text-xs font-semibold text-zinc-500 dark:text-zinc-400">{t("capture.quick.title")}</span>
        <button
          type="button"
          aria-label={t("capture.quick.close")}
          title={t("capture.quick.close")}
          onClick={() => void hide()}
          className="grid size-7 place-items-center rounded-md text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800"
        >
          <X className="size-4" aria-hidden />
        </button>
      </div>
      <textarea
        ref={ref}
        autoFocus
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder={t("capture.quick.placeholder")}
        aria-label={t("capture.quick.title")}
        className="min-h-0 flex-1 resize-none bg-transparent p-3 text-sm outline-none placeholder:text-zinc-400"
      />
      <div className="flex shrink-0 items-center gap-2 border-t border-zinc-200 p-2 dark:border-zinc-800">
        <select
          aria-label={t("capture.quick.project")}
          value={dest}
          onChange={(e) => setProjectId(e.target.value)}
          className="min-w-0 max-w-[45%] rounded-lg border border-zinc-300 bg-white px-2 py-1.5 text-sm dark:border-zinc-700 dark:bg-zinc-800"
        >
          {projects.map((p) => (
            <option key={p.id} value={p.id}>{p.name}</option>
          ))}
        </select>
        <span role="alert" className="min-w-0 flex-1 truncate text-xs text-amber-700 dark:text-amber-300">{error}</span>
        <span className="hidden text-xs text-zinc-400 sm:inline">Ctrl+Entrée</span>
        <button
          type="button"
          onClick={() => void save()}
          disabled={!text.trim() || busy}
          className="h-8 rounded-lg bg-indigo-600 px-3 text-sm font-medium text-white hover:bg-indigo-500 disabled:bg-indigo-600/40"
        >
          {t("capture.quick.save")}
        </button>
      </div>
    </div>
  );
}
