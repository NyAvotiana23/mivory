import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Link } from "react-router";
import { CheckCheck, FileText, Mic } from "lucide-react";
import type { NoteStatus, NoteSummary } from "../../lib/api";
import { formatDateTime, formatDuration } from "../../lib/dates";
import { Badge } from "../../components/ui";
import { parseSnippet } from "../search/highlight";

const tone = (s: NoteStatus) =>
  s === "analyzed" ? "green" : s === "error_stt" || s === "error_llm" ? "red" : s === "transcribing" || s === "analyzing" || s === "recording" ? "amber" : "neutral";

export function NoteStatusBadge({ status }: { status: NoteStatus }) {
  const { t } = useTranslation();
  return <Badge tone={tone(status)}>{t(`noteStatus.${status}`)}</Badge>;
}

export function Snippet({ text }: { text: string }) {
  return (
    <>
      {parseSnippet(text).map((s, i) =>
        s.match ? <mark key={i} className="rounded-sm bg-amber-200/70 px-0.5 text-inherit dark:bg-amber-500/25">{s.text}</mark> : <span key={i}>{s.text}</span>,
      )}
    </>
  );
}

/** Ligne de note : icone type, titre, resume ou extrait, meta. `highlight` = extrait FTS avec marqueurs. */
export function NoteRow({ note, highlight, trailing }: { note: NoteSummary; highlight?: boolean; trailing?: ReactNode }) {
  const { t } = useTranslation();
  const Icon = note.kind === "voice" ? Mic : FileText;
  const body = highlight ? note.snippet : (note.summary ?? note.snippet.replace(/\s+/g, " "));
  return (
    <div className="flex items-start gap-1 rounded-lg hover:bg-hover">
      <Link to={`/notes/${note.id}`} className="flex min-w-0 flex-1 items-start gap-3 px-2 py-2">
        <Icon size={16} className="mt-0.5 shrink-0 text-ink-3" aria-label={t(`notes.kind.${note.kind}`)} />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span className="truncate font-medium">{note.title || t("notes.untitled")}</span>
            {note.transcript_verified && <CheckCheck size={14} className="shrink-0 text-emerald-700 dark:text-emerald-400" aria-label={t("notes.verifiedBadge")} />}
            {note.status !== "analyzed" && <NoteStatusBadge status={note.status} />}
          </div>
          {body && (
            <p className="mt-0.5 line-clamp-2 text-ink-3">
              {highlight ? <Snippet text={body} /> : body}
            </p>
          )}
          <p className="mt-1 flex flex-wrap gap-x-3 text-xs text-ink-3">
            <span className="font-mono tabular-nums">{formatDateTime(note.captured_at)}</span>
            {note.duration_ms != null && <span className="font-mono tabular-nums">{formatDuration(note.duration_ms)}</span>}
            {note.language && <span className="uppercase">{note.language}</span>}
            {note.category && <span>{note.category}</span>}
          </p>
        </div>
      </Link>
      {trailing && <div className="shrink-0 self-center pr-2">{trailing}</div>}
    </div>
  );
}
