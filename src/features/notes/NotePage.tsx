import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate, useParams } from "react-router";
import { Archive, ArchiveRestore, ArrowLeft, ClipboardCopy, ClipboardPaste, Download, FolderInput, History, RotateCw, Sparkles, Trash2 } from "lucide-react";
import { aiManualApply, aiManualPrompt, aiReanalyze, aiRetry, api, type NoteDetail } from "../../lib/api";
import { EVT, useTauriEvent, type NoteStatusEvent } from "../../lib/events";
import { formatDateTime } from "../../lib/dates";
import { Badge, Button, Checkbox, Dialog, EmptyState, Panel, Select, Textarea, toast, toastError } from "../../components/ui";
import { TaskRow } from "../tasks/TaskRow";
import { useProjects } from "../tasks/hooks";
import { AudioPlayer } from "./AudioPlayer";
import { NoteEditor, noteSavesSettled } from "./NoteEditor";
import { NoteStatusBadge } from "./noteUi";
import { exportMarkdown } from "./exportMd";
import { q } from "../../lib/queries";

const LANGS = ["fr", "mg", "en"];

export default function NotePage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const qc = useQueryClient();
  const { id = "" } = useParams();
  const [editorVersion, setEditorVersion] = useState(0);
  const [moving, setMoving] = useState(false);
  const [history, setHistory] = useState(false);
  const { data, isLoading } = useQuery(q.notes.get(id));
  useTauriEvent<NoteStatusEvent>(EVT.noteStatus, (e) => e.note_id === id && qc.invalidateQueries({ queryKey: ["notes"] }));

  const onError = toastError;
  const verified = useMutation({ mutationFn: (v: boolean) => api.notes.setVerified(id, v), onError });
  const language = useMutation({ mutationFn: (l: string) => api.notes.setLanguage(id, l), onError });
  const archive = useMutation({ mutationFn: (a: boolean) => api.notes.archive(id, a), onError });
  const trash = useMutation({
    mutationFn: () => api.notes.trash(id),
    onSuccess: () => {
      toast("info", t("notes.trashed"));
      navigate(-1);
    },
    onError,
  });
  const retry = useMutation({ mutationFn: () => aiRetry(id), onSuccess: () => toast("info", t("notes.retryStarted")), onError });
  const reanalyze = useMutation({ mutationFn: () => aiReanalyze(id), onSuccess: () => toast("info", t("notes.reanalyzeStarted")), onError });

  if (isLoading) return <div className="p-6 text-ink-3">{t("common.loading")}</div>;
  if (!data) return <EmptyState title={t("notes.notFound")} />;
  const { note, audio, tasks } = data;
  const isError = note.status === "error_stt" || note.status === "error_llm";
  const busy = note.status === "transcribing" || note.status === "analyzing";

  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-4 px-6 pt-5 pb-10">
      <header className="flex flex-col gap-2">
        <button type="button" onClick={() => navigate(-1)} className="flex w-fit items-center gap-1 text-xs text-ink-3 hover:text-ink">
          <ArrowLeft size={14} /> {t("notes.back")}
        </button>
        <div className="flex flex-wrap items-center gap-3">
          <h1 className="min-w-0 flex-1 truncate text-xl font-medium">{note.title || t("notes.untitled")}</h1>
          <Badge>{t(`notes.kind.${note.kind}`)}</Badge>
          <NoteStatusBadge status={note.status} />
          {note.archived_at && <Badge>{t("notes.archivedBadge")}</Badge>}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="mr-2 text-xs text-ink-3">{t("notes.capturedAt", { date: formatDateTime(note.captured_at) })}</span>
          <Button size="sm" onClick={() => setHistory(true)}><History size={14} /> {t("notes.history")}</Button>
          <Button size="sm" onClick={() => setMoving(true)}><FolderInput size={14} /> {t("notes.move")}</Button>
          <Button size="sm" onClick={() => exportMarkdown({ note_id: id }, note.title || "note")}><Download size={14} /> {t("notes.export")}</Button>
          <Button size="sm" onClick={() => archive.mutate(!note.archived_at)}>
            {note.archived_at ? <ArchiveRestore size={14} /> : <Archive size={14} />} {note.archived_at ? t("notes.unarchive") : t("notes.archive")}
          </Button>
          <Button size="sm" variant="ghost" className="text-red-600 dark:text-red-400" onClick={() => trash.mutate()}>
            <Trash2 size={14} /> {t("notes.trash")}
          </Button>
        </div>
      </header>

      <div className="grid gap-4 lg:grid-cols-[1fr_22rem]">
        <div className="flex min-w-0 flex-col gap-4">
          {note.kind === "voice" && (
            <Panel title={t("notes.listen")}>
              {audio ? <AudioPlayer path={audio.path} /> : <p className="text-sm text-ink-3">{t("notes.noAudio")}</p>}
            </Panel>
          )}

          <Panel title={t("notes.transcription")} hint={t("notes.transcriptionHint")}>
            {note.transcript ? (
              <div aria-readonly="true" tabIndex={0} className="max-h-56 overflow-y-auto rounded-lg bg-sunken p-3 whitespace-pre-wrap text-ink-2">
                {note.transcript}
              </div>
            ) : (
              <p className="text-sm text-ink-3">{t("notes.noTranscript")}</p>
            )}
            <div className="mt-3 flex flex-wrap items-center gap-4">
              <Select aria-label={t("notes.language")} className="w-auto!" value={note.language ?? ""} onChange={(e) => language.mutate(e.target.value)}>
                {!note.language && <option value="">{t("notes.language")}</option>}
                {LANGS.map((l) => <option key={l} value={l}>{t(`notes.lang.${l}`)}</option>)}
              </Select>
              <div>
                <Checkbox label={t("notes.verified")} checked={note.transcript_verified} onChange={(e) => verified.mutate(e.target.checked)} />
                <p className="text-xs text-ink-3">{t("notes.verifiedHint")}</p>
              </div>
            </div>
          </Panel>

          <Panel title={t("notes.writing")}>
            <NoteEditor key={`${note.id}:${editorVersion}`} noteId={note.id} initial={note.content_md} />
          </Panel>
        </div>

        <aside className="flex min-w-0 flex-col gap-4">
          <AnalysisPanel
            data={data}
            isError={isError}
            busy={busy}
            onRetry={() => retry.mutate()}
            onReanalyze={() => reanalyze.mutate()}
            pending={retry.isPending || reanalyze.isPending}
          />
          <Panel title={t("notes.createdTasks")}>
            {tasks.length ? <div className="-mx-2 flex flex-col">{tasks.map((x) => <TaskRow key={x.id} task={x} />)}</div> : <p className="text-sm text-ink-3">{t("notes.noTasks")}</p>}
          </Panel>
        </aside>
      </div>

      <MoveDialog data={data} open={moving} onClose={() => setMoving(false)} />
      <HistoryDialog noteId={id} open={history} onClose={() => setHistory(false)} onRestored={() => setEditorVersion((v) => v + 1)} />
    </div>
  );
}

function AnalysisPanel({ data, isError, busy, onRetry, onReanalyze, pending }: {
  data: NoteDetail; isError: boolean; busy: boolean; onRetry: () => void; onReanalyze: () => void; pending: boolean;
}) {
  const { t } = useTranslation();
  const { note, analysis } = data;
  return (
    <Panel
      title={t("notes.analysis")}
      action={
        isError ? (
          <Button size="sm" variant="primary" disabled={pending} onClick={onRetry}><RotateCw size={14} /> {t("notes.retry")}</Button>
        ) : (
          <Button size="sm" disabled={pending || busy || note.status === "recording"} onClick={onReanalyze}><Sparkles size={14} /> {t("notes.reanalyze")}</Button>
        )
      }
    >
      <div className="mb-3 flex items-center gap-2 text-xs text-ink-3">
        {t("notes.aiStatus")} <NoteStatusBadge status={note.status} />
      </div>
      {isError && note.ai_error && (
        <p role="alert" className="mb-3 rounded-lg bg-red-50 p-2.5 text-sm text-red-800 dark:bg-red-950/50 dark:text-red-300">{note.ai_error}</p>
      )}
      {!analysis ? (
        <p className="text-sm text-ink-3">{t("notes.noAnalysis")}</p>
      ) : (
        <div className="flex flex-col gap-3 text-sm">
          <div>
            <h3 className="mb-0.5 text-xs font-medium text-ink-3">{t("notes.summary")}</h3>
            <p>{analysis.summary}</p>
          </div>
          {analysis.category && (
            <div>
              <h3 className="mb-0.5 text-xs font-medium text-ink-3">{t("notes.category")}</h3>
              <Badge tone="accent">{analysis.category}</Badge>
            </div>
          )}
          {analysis.topics.length > 0 && (
            <div>
              <h3 className="mb-1 text-xs font-medium text-ink-3">{t("notes.topics")}</h3>
              <div className="flex flex-wrap gap-1">{analysis.topics.map((x) => <Badge key={x}>{x}</Badge>)}</div>
            </div>
          )}
          {analysis.open_questions.length > 0 && (
            <div>
              <h3 className="mb-0.5 text-xs font-medium text-ink-3">{t("notes.openQuestions")}</h3>
              <ul className="list-disc pl-4">{analysis.open_questions.map((q, i) => <li key={i}>{q}</li>)}</ul>
            </div>
          )}
          {analysis.model && <p className="text-xs text-ink-3">{t("notes.model", { model: analysis.model })}</p>}
        </div>
      )}
      <ManualAnalysis noteId={note.id} disabled={busy || note.status === "recording"} />
    </Panel>
  );
}

/** Analyse via une IA externe : copier le prompt, coller la reponse JSON. */
function ManualAnalysis({ noteId, disabled }: { noteId: string; disabled: boolean }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const copy = useMutation({
    mutationFn: async () => navigator.clipboard.writeText(await aiManualPrompt(noteId)),
    onSuccess: () => toast("info", t("notes.manualCopied")),
    onError: toastError,
  });
  const apply = useMutation({
    mutationFn: () => aiManualApply(noteId, text),
    onSuccess: (count) => {
      toast("success", t("notes.manualApplied", { count }));
      setOpen(false);
      setText("");
    },
    onError: toastError,
  });
  return (
    <div className="mt-3 flex flex-wrap gap-2 border-t border-line pt-3">
      <Button size="sm" disabled={disabled || copy.isPending} onClick={() => copy.mutate()}><ClipboardCopy size={14} /> {t("notes.manualCopy")}</Button>
      <Button size="sm" disabled={disabled} onClick={() => setOpen(true)}><ClipboardPaste size={14} /> {t("notes.manualPaste")}</Button>
      <Dialog
        open={open}
        onClose={() => setOpen(false)}
        title={t("notes.manualTitle")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>{t("common.cancel")}</Button>
            <Button variant="primary" disabled={!text.trim() || apply.isPending} onClick={() => apply.mutate()}>{t("notes.manualApply")}</Button>
          </>
        }
      >
        <p className="mb-2 text-sm text-ink-3">{t("notes.manualHint")}</p>
        <Textarea aria-label={t("notes.manualTitle")} rows={12} className="font-mono text-xs" value={text} onChange={(e) => setText(e.target.value)} />
      </Dialog>
    </div>
  );
}

function MoveDialog({ data, open, onClose }: { data: NoteDetail; open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const { data: projects = [] } = useProjects();
  const [target, setTarget] = useState("");
  const dest = target || projects.find((p) => p.id !== data.note.project_id)?.id || "";
  const count = data.tasks.filter((x) => x.source_note_id === data.note.id).length;
  const move = useMutation({
    mutationFn: () => api.notes.move(data.note.id, dest),
    onSuccess: () => {
      toast("success", t("notes.moved"));
      onClose();
    },
    onError: toastError,
  });
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={t("notes.moveTitle")}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" disabled={!dest || dest === data.note.project_id || move.isPending} onClick={() => move.mutate()}>{t("notes.moveConfirm")}</Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <Select label={t("notes.moveBody")} value={dest} onChange={(e) => setTarget(e.target.value)}>
          {projects.filter((p) => p.id !== data.note.project_id).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </Select>
        <p className="text-sm text-ink-2">{count ? t("notes.moveTasks", { count }) : t("notes.moveNoTasks")}</p>
      </div>
    </Dialog>
  );
}

function HistoryDialog({ noteId, open, onClose, onRestored }: { noteId: string; open: boolean; onClose: () => void; onRestored: () => void }) {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const { data: versions = [] } = useQuery({ ...q.notes.versions(noteId), enabled: open });
  const restore = useMutation({
    // Ouvrir ce dialogue fait perdre le focus a l'editeur, qui lance sa sauvegarde : on attend qu'elle finisse.
    mutationFn: (vid: number) => noteSavesSettled().then(() => api.notes.restoreVersion(noteId, vid)),
    onSuccess: () => {
      toast("success", t("notes.restored"));
      qc.invalidateQueries({ queryKey: ["notes"] });
      onRestored();
      onClose();
    },
    onError: toastError,
  });
  return (
    <Dialog open={open} onClose={onClose} title={t("notes.historyTitle")}>
      <div className="flex max-h-[60vh] flex-col gap-1 overflow-y-auto">
        {versions.length === 0 && <p className="py-4 text-sm text-ink-3">{t("notes.historyEmpty")}</p>}
        {versions.map((v) => (
          <div key={v.id} className="flex items-start gap-3 rounded-lg px-2 py-2 hover:bg-hover">
            <div className="min-w-0 flex-1">
              <p className="text-xs font-medium text-ink-2">{formatDateTime(v.created_at)}</p>
              <p className="line-clamp-2 text-sm text-ink-3">{v.content_md.slice(0, 160) || "—"}</p>
            </div>
            <Button size="sm" disabled={restore.isPending} onClick={() => restore.mutate(v.id)}>{t("notes.restore")}</Button>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
