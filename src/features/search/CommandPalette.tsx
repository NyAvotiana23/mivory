import { useEffect, useRef, useState } from "react";
import clsx from "clsx";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { CheckSquare, FileText, Mic } from "lucide-react";
import { Dialog } from "../../components/ui";
import { fieldClass } from "../../components/ui/Input";
import { Snippet } from "../notes/noteUi";
import { openTask } from "../tasks/bus";
import { useSearch, type SearchItem } from "./useSearch";

/** Palette Ctrl+K : recherche plein texte notes + taches, navigation clavier. */
export function CommandPalette() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const { q, items } = useSearch(query);
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setOpen(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  useEffect(() => setCursor(0), [q]);
  useEffect(() => {
    listRef.current?.children[cursor]?.scrollIntoView({ block: "nearest" });
  }, [cursor]);

  const close = () => {
    setOpen(false);
    setQuery("");
  };
  const pick = (it: SearchItem) => {
    close();
    if (it.type === "note") navigate(`/notes/${it.note.id}`);
    else openTask(it.task.id);
  };
  const onKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setCursor((c) => Math.min(c + 1, items.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setCursor((c) => Math.max(c - 1, 0));
    } else if (e.key === "Enter" && items[cursor]) {
      e.preventDefault();
      pick(items[cursor]);
    }
  };

  return (
    <Dialog open={open} onClose={close} title={t("search.palette")}>
      <div onKeyDown={onKeyDown} className="flex flex-col gap-2">
        <input
          autoFocus
          role="combobox"
          aria-expanded={items.length > 0}
          aria-controls="palette-results"
          aria-label={t("search.palette")}
          placeholder={t("search.placeholder")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          className={fieldClass}
        />
        <ul id="palette-results" role="listbox" ref={listRef} className="max-h-72 overflow-y-auto">
          {items.map((it, i) => (
            <li
              key={it.type === "note" ? "n" + it.note.id : "t" + it.task.id}
              role="option"
              aria-selected={i === cursor}
              onMouseEnter={() => setCursor(i)}
              onClick={() => pick(it)}
              className={clsx("flex cursor-pointer items-start gap-2.5 rounded-lg px-2.5 py-2", i === cursor && "bg-indigo-50 dark:bg-indigo-950/60")}
            >
              {it.type === "task" ? <CheckSquare size={15} className="mt-0.5 shrink-0 text-zinc-400" aria-hidden /> : it.note.kind === "voice" ? <Mic size={15} className="mt-0.5 shrink-0 text-zinc-400" aria-hidden /> : <FileText size={15} className="mt-0.5 shrink-0 text-zinc-400" aria-hidden />}
              <div className="min-w-0">
                <p className="truncate">{it.type === "note" ? it.note.title || t("notes.untitled") : it.task.title}</p>
                <p className="line-clamp-1 text-xs text-zinc-500">
                  {it.type === "note" ? <Snippet text={it.note.snippet} /> : it.task.project_name}
                </p>
              </div>
            </li>
          ))}
          {q && items.length === 0 && <li className="px-2 py-4 text-sm text-zinc-500">{t("search.empty", { q })}</li>}
        </ul>
        <p className="text-xs text-zinc-400">{t("search.hintKeys")}</p>
      </div>
    </Dialog>
  );
}
