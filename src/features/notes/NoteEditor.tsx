import "./editor.css";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { EditorContent, useEditor, useEditorState } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { Markdown } from "tiptap-markdown";
import clsx from "clsx";
import { Bold, Heading2, Italic, List, ListOrdered } from "lucide-react";
import { api } from "../../lib/api";
import { toast } from "../../components/ui";

type SaveState = "idle" | "dirty" | "saving" | "saved" | "error";
const DEBOUNCE_MS = 800;

let inflight: Promise<unknown> = Promise.resolve();
/** Se resout quand la sauvegarde automatique en cours est terminee. A attendre avant de restaurer une version,
 *  sinon cette sauvegarde arrive apres la restauration et l'ecrase. */
export const noteSavesSettled = () => inflight;

/** Redaction : TipTap + Markdown, sauvegarde automatique avec debounce (F-NOTE-03). A remonter (key) pour recharger le contenu. */
export function NoteEditor({ noteId, initial, onSavedState }: { noteId: string; initial: string; onSavedState?: (s: SaveState) => void }) {
  const { t } = useTranslation();
  const [state, setStateRaw] = useState<SaveState>("idle");
  const setState = (s: SaveState) => {
    setStateRaw(s);
    onSavedState?.(s);
  };
  const pending = useRef<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const flush = () => {
    clearTimeout(timer.current);
    const content = pending.current;
    if (content === null) return;
    pending.current = null;
    setState("saving");
    inflight = api.notes
      .updateContent(noteId, content)
      .then(() => setState(pending.current === null ? "saved" : "dirty"))
      .catch((e) => {
        setState("error");
        toast("error", `${t("notes.saveError")} : ${e}`);
      });
  };

  const editor = useEditor({
    extensions: [StarterKit, Markdown.configure({ html: false, tightLists: true })],
    content: initial,
    editorProps: { attributes: { "aria-label": t("notes.writing"), class: "tiptap-prose min-h-40 px-3 py-2 outline-none" } },
    onUpdate: ({ editor }) => {
      // tiptap-markdown expose getMarkdown() dans editor.storage.markdown
      pending.current = (editor.storage as unknown as { markdown: { getMarkdown(): string } }).markdown.getMarkdown();
      setState("dirty");
      clearTimeout(timer.current);
      timer.current = setTimeout(flush, DEBOUNCE_MS);
    },
  });

  // Sauvegarde en attente a la fermeture.
  useEffect(() => () => flush(), []); // eslint-disable-line react-hooks/exhaustive-deps

  const active = useEditorState({
    editor,
    selector: ({ editor: e }) => ({
      bold: !!e?.isActive("bold"),
      italic: !!e?.isActive("italic"),
      h2: !!e?.isActive("heading", { level: 2 }),
      ul: !!e?.isActive("bulletList"),
      ol: !!e?.isActive("orderedList"),
    }),
  });

  const btn = (on: boolean, label: string, run: () => void, icon: React.ReactNode) => (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-pressed={on}
      onClick={run}
      className={clsx("rounded-md p-1.5", on ? "bg-accent-soft text-accent" : "text-ink-2 hover:bg-hover")}
    >
      {icon}
    </button>
  );

  return (
    <div className="rounded-lg border border-line-strong bg-surface">
      <div className="flex items-center gap-0.5 border-b border-line px-1.5 py-1">
        {editor && (
          <>
            {btn(active?.bold ?? false, t("notes.bold"), () => editor.chain().focus().toggleBold().run(), <Bold size={14} />)}
            {btn(active?.italic ?? false, t("notes.italic"), () => editor.chain().focus().toggleItalic().run(), <Italic size={14} />)}
            {btn(active?.h2 ?? false, t("notes.heading"), () => editor.chain().focus().toggleHeading({ level: 2 }).run(), <Heading2 size={14} />)}
            {btn(active?.ul ?? false, t("notes.bulletList"), () => editor.chain().focus().toggleBulletList().run(), <List size={14} />)}
            {btn(active?.ol ?? false, t("notes.orderedList"), () => editor.chain().focus().toggleOrderedList().run(), <ListOrdered size={14} />)}
          </>
        )}
        <span className="ml-auto pr-2 text-xs text-ink-3" role="status" aria-live="polite">
          {state === "saving" || state === "dirty" ? t("notes.saving") : state === "saved" ? t("notes.saved") : state === "error" ? t("notes.saveError") : ""}
        </span>
      </div>
      <EditorContent editor={editor} onBlur={flush} />
    </div>
  );
}
