import { useEffect, useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useLocation, useNavigate } from "react-router";
import { Trash2, X } from "lucide-react";
import { api, TASK_STATUSES, type NewTask, type TaskDetail, type TaskStatus } from "../../lib/api";
import { Badge, Button, Dialog, Input, Select, Textarea, toast, toastError } from "../../components/ui";
import { NEW_TASK, OPEN_TASK } from "./bus";
import { deleteTask, useProjects } from "./hooks";
import { AiBadge } from "./TaskRow";
import { q } from "../../lib/queries";

/** A monter une fois (dans le Router) : detail de tache, creation (Ctrl+Shift+N), ecoute du bus. */
export function TaskHost() {
  const { pathname } = useLocation();
  const [openId, setOpenId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Partial<NewTask> | null>(null);

  useEffect(() => {
    const onOpen = (e: Event) => setOpenId((e as CustomEvent<string>).detail);
    const onNew = (e: Event) => setDraft((e as CustomEvent<Partial<NewTask>>).detail ?? {});
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        setDraft({});
      }
    };
    window.addEventListener(OPEN_TASK, onOpen);
    window.addEventListener(NEW_TASK, onNew);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener(OPEN_TASK, onOpen);
      window.removeEventListener(NEW_TASK, onNew);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  const routeProject = /^\/projects\/([^/]+)/.exec(pathname)?.[1];
  return (
    <>
      <TaskDetailDialog id={openId} onClose={() => setOpenId(null)} />
      <NewTaskDialog draft={draft} routeProject={routeProject} onClose={() => setDraft(null)} />
    </>
  );
}

function TaskDetailDialog({ id, onClose }: { id: string | null; onClose: () => void }) {
  const { data } = useQuery(q.tasks.get(id ?? ""));
  const { t } = useTranslation();
  return (
    <Dialog open={!!id} onClose={onClose} title={t("tasks.detail")}>
      {data && data.task.id === id ? (
        <TaskForm key={data.task.id + data.task.updated_at} detail={data} onClose={onClose} />
      ) : (
        <p className="text-ink-3">{t("common.loading")}</p>
      )}
    </Dialog>
  );
}

function TaskForm({ detail, onClose }: { detail: TaskDetail; onClose: () => void }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { task, subtasks, notes } = detail;
  const { data: projects = [] } = useProjects();
  const [f, setF] = useState({
    title: task.title,
    description: task.description,
    project_id: task.project_id,
    status: task.status,
    priority: task.priority,
    due_date: task.due_date ?? "",
    due_time: task.due_time ?? "",
    planned_date: task.planned_date ?? "",
    estimate: task.estimate_min?.toString() ?? "",
    tags: task.tags.join(", "),
  });
  const [newSub, setNewSub] = useState("");
  const set = <K extends keyof typeof f>(k: K, v: (typeof f)[K]) => setF((x) => ({ ...x, [k]: v }));
  const onError = toastError;

  const save = useMutation({
    mutationFn: () =>
      api.tasks.update(task.id, {
        title: f.title,
        description: f.description,
        project_id: f.project_id,
        status: f.status,
        priority: f.priority,
        due_date: f.due_date || null,
        due_time: (f.due_date && f.due_time) || null,
        planned_date: f.planned_date || null,
        estimate_min: f.estimate ? Math.max(0, parseInt(f.estimate, 10) || 0) : null,
        tags: f.tags.split(",").map((x) => x.trim()).filter(Boolean),
      }),
    onSuccess: () => {
      toast("success", t("tasks.saved"));
      onClose();
    },
    onError,
  });
  const del = useMutation({
    mutationFn: () => deleteTask(task.id),
    onSuccess: onClose,
    onError,
  });
  const addSub = useMutation({ mutationFn: (title: string) => api.subtasks.create(task.id, title), onSuccess: () => setNewSub(""), onError });
  const toggleSub = useMutation({ mutationFn: (s: { id: string; done: boolean }) => api.subtasks.update(s.id, { done: s.done }), onError });
  const delSub = useMutation({ mutationFn: (sid: string) => api.subtasks.delete(sid), onError });

  const goNote = (nid: string) => {
    onClose();
    navigate(`/notes/${nid}`);
  };

  return (
    <div className="flex max-h-[70vh] flex-col gap-3 overflow-y-auto pr-1">
      <div className="flex flex-wrap items-center gap-2">
        {task.origin === "ai" && <AiBadge />}
        {task.user_edited && task.origin === "ai" && <span className="text-xs text-ink-3">{t("tasks.edited")}</span>}
      </div>
      <Input label={t("tasks.titleField")} value={f.title} onChange={(e) => set("title", e.target.value)} />
      <Textarea label={t("tasks.description")} value={f.description} onChange={(e) => set("description", e.target.value)} />
      <div className="grid grid-cols-2 gap-3">
        <Select label={t("tasks.project")} value={f.project_id} onChange={(e) => set("project_id", e.target.value)}>
          {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </Select>
        <Select label={t("tasks.status")} value={f.status} onChange={(e) => set("status", e.target.value as TaskStatus)}>
          {TASK_STATUSES.map((s) => <option key={s} value={s}>{t(`status.${s}`)}</option>)}
        </Select>
        <Select label={t("tasks.priority")} value={f.priority} onChange={(e) => set("priority", Number(e.target.value) as 1 | 2 | 3 | 4)}>
          {[1, 2, 3, 4].map((p) => <option key={p} value={p}>P{p} {t(`priority.${p}`)}</option>)}
        </Select>
        <Input label={t("tasks.estimate")} type="number" min={0} value={f.estimate} onChange={(e) => set("estimate", e.target.value)} />
        <Input label={t("tasks.due")} type="date" value={f.due_date} onChange={(e) => set("due_date", e.target.value)} />
        <Input label={t("tasks.dueTime")} type="time" disabled={!f.due_date} value={f.due_date ? f.due_time : ""} onChange={(e) => set("due_time", e.target.value)} />
        <Input label={t("tasks.planned")} type="date" value={f.planned_date} onChange={(e) => set("planned_date", e.target.value)} />
      </div>
      <Input label={`${t("tasks.tags")} (${t("tasks.tagsHint")})`} value={f.tags} onChange={(e) => set("tags", e.target.value)} />

      <section aria-label={t("tasks.subtasks")} className="flex flex-col gap-1">
        <h3 className="text-xs font-medium text-ink-2">{t("tasks.subtasks")}</h3>
        {subtasks.map((s) => (
          <div key={s.id} className="flex items-center gap-2">
            <input type="checkbox" checked={s.done} onChange={(e) => toggleSub.mutate({ id: s.id, done: e.target.checked })} aria-label={s.title} className="size-4 accent-accent" />
            <span className={s.done ? "flex-1 text-ink-3 line-through" : "flex-1"}>{s.title}</span>
            <button type="button" aria-label={t("tasks.removeSubtask")} onClick={() => delSub.mutate(s.id)} className="rounded p-1 text-ink-3 hover:text-red-600">
              <X size={14} />
            </button>
          </div>
        ))}
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (newSub.trim()) addSub.mutate(newSub.trim());
          }}
        >
          <Input aria-label={t("tasks.addSubtask")} placeholder={t("tasks.subtaskPlaceholder")} value={newSub} onChange={(e) => setNewSub(e.target.value)} />
        </form>
      </section>

      {(notes.length > 0 || task.reasoning) && (
        <section className="flex flex-col gap-1.5 rounded-lg bg-sunken p-3 text-sm">
          {notes.map((n) => (
            <button key={n.id} type="button" onClick={() => goNote(n.id)} className="flex items-center gap-2 text-left text-accent hover:underline">
              <Badge>{n.relation === "source" ? t("tasks.sourceNote") : t("tasks.linkedNotes")}</Badge>
              <span className="truncate">{n.title || t("notes.untitled")}</span>
            </button>
          ))}
          {task.reasoning && (
            <p className="text-ink-2">
              <span className="font-medium">{t("tasks.reasoning")} : </span>
              {task.reasoning}
            </p>
          )}
        </section>
      )}

      <div className="flex items-center justify-between pt-1">
        <Button variant="ghost" onClick={() => del.mutate()} className="text-red-600 dark:text-red-400">
          <Trash2 size={14} /> {t("tasks.delete")}
        </Button>
        <div className="flex gap-2">
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" disabled={!f.title.trim() || save.isPending} onClick={() => save.mutate()}>{t("common.save")}</Button>
        </div>
      </div>
    </div>
  );
}

function NewTaskDialog({ draft, routeProject, onClose }: { draft: Partial<NewTask> | null; routeProject?: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Dialog open={!!draft} onClose={onClose} title={t("tasks.newTitle")}>
      {draft && <NewTaskForm draft={draft} routeProject={routeProject} onClose={onClose} />}
    </Dialog>
  );
}

function NewTaskForm({ draft, routeProject, onClose }: { draft: Partial<NewTask>; routeProject?: string; onClose: () => void }) {
  const { t } = useTranslation();
  const { data: projects = [] } = useProjects();
  const [title, setTitle] = useState("");
  const [projectId, setProjectId] = useState(draft.project_id ?? routeProject ?? "");
  const [priority, setPriority] = useState(draft.priority ?? 3);
  const [due, setDue] = useState(draft.due_date ?? "");
  const [planned, setPlanned] = useState(draft.planned_date ?? "");
  const pid = projectId || projects.find((p) => p.is_default)?.id || projects[0]?.id || "";

  const create = useMutation({
    mutationFn: () => api.tasks.create({ ...draft, project_id: pid, title: title.trim(), priority, due_date: due || null, planned_date: planned || null }),
    onSuccess: () => {
      toast("success", t("tasks.created"));
      onClose();
    },
    onError: toastError,
  });

  return (
    <form
      className="flex flex-col gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        if (title.trim() && pid) create.mutate();
      }}
    >
      <Input label={t("tasks.titleField")} autoFocus placeholder={t("tasks.titlePlaceholder")} value={title} onChange={(e) => setTitle(e.target.value)} />
      <div className="grid grid-cols-2 gap-3">
        <Select label={t("tasks.project")} value={pid} onChange={(e) => setProjectId(e.target.value)}>
          {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </Select>
        <Select label={t("tasks.priority")} value={priority} onChange={(e) => setPriority(Number(e.target.value))}>
          {[1, 2, 3, 4].map((p) => <option key={p} value={p}>P{p} {t(`priority.${p}`)}</option>)}
        </Select>
        <Input label={t("tasks.due")} type="date" value={due} onChange={(e) => setDue(e.target.value)} />
        <Input label={t("tasks.planned")} type="date" value={planned} onChange={(e) => setPlanned(e.target.value)} />
      </div>
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" type="submit" disabled={!title.trim() || !pid || create.isPending}>{t("common.create")}</Button>
      </div>
    </form>
  );
}
