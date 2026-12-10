import { useCallback, useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { X } from "lucide-react";
import { api, captureApi, errMsg } from "../../lib/api";
import { useInvalidateOnDataChanged, useTauriEvent } from "../../lib/events";
import { useAppearance, useSetting } from "../../lib/theme";
import { q } from "../../lib/queries";
import clsx from "clsx";
import { Button, Kbd, fieldClass } from "../../components/ui";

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
  const { data: projects = [] } = useQuery(q.projects.list());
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
      setError(errMsg(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="flex h-full flex-col overflow-hidden rounded-xl border border-line-strong bg-surface text-ink"
      onKeyDown={(e) => {
        if (e.key === "Escape") void hide();
        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          void save();
        }
      }}
    >
      <div data-tauri-drag-region className="flex h-9 shrink-0 items-center justify-between border-b border-line pr-1.5 pl-3">
        <span className="pointer-events-none text-xs font-medium text-ink-3">{t("capture.quick.title")}</span>
        <button
          type="button"
          aria-label={t("capture.quick.close")}
          title={t("capture.quick.close")}
          onClick={() => void hide()}
          className="grid size-7 place-items-center rounded-md text-ink-3 hover:bg-hover"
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
        className="min-h-0 flex-1 resize-none bg-transparent p-3 text-sm outline-none placeholder:text-ink-3"
      />
      <div className="flex shrink-0 items-center gap-2 border-t border-line p-2">
        <select
          aria-label={t("capture.quick.project")}
          value={dest}
          onChange={(e) => setProjectId(e.target.value)}
          className={clsx(fieldClass, "w-auto max-w-[45%]")}
        >
          {projects.map((p) => (
            <option key={p.id} value={p.id}>{p.name}</option>
          ))}
        </select>
        <span role="alert" className="min-w-0 flex-1 truncate text-xs text-amber-700 dark:text-amber-300">{error}</span>
        <span className="hidden sm:inline"><Kbd>{t("capture.quick.saveKeys")}</Kbd></span>
        <Button variant="primary" size="sm" onClick={() => void save()} disabled={!text.trim() || busy}>
          {t("capture.quick.save")}
        </Button>
      </div>
    </div>
  );
}
