import { useState } from "react";
import clsx from "clsx";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import {
  DndContext, DragOverlay, KeyboardSensor, PointerSensor, closestCorners, useDroppable, useSensor, useSensors,
  type DragEndEvent, type DragStartEvent,
} from "@dnd-kit/core";
import { SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from "@dnd-kit/sortable";
import { Eye, ListChecks, MoreHorizontal, Plus } from "lucide-react";
import { api, TASK_STATUSES, type KanbanColumn, type Task, type TaskStatus } from "../../lib/api";
import { formatDate } from "../../lib/dates";
import { Button, Dialog, Input, PriorityBadge, Select, toast } from "../../components/ui";
import { openNewTask, openTask } from "../tasks/bus";
import { useAutoAccept } from "../tasks/hooks";
import { AiBadge, DueLabel } from "../tasks/TaskRow";
import { matchesDue, type DueFilter } from "../tasks/ProjectTasksTab";
import { assignColumns, dropPosition, sortCards, visibleColumns, type Sort } from "./logic";

export interface BoardFilters { priority: string; tag: string; due: DueFilter; origin: string; sort: Sort }
export const NO_FILTERS: BoardFilters = { priority: "", tag: "", due: "", origin: "", sort: "manual" };

const colName = (c: KanbanColumn, t: (k: string) => string) => c.name ?? t(`status.${c.status_key}`);

function Card({ task, overlay }: { task: Task; overlay?: boolean }) {
  const { t } = useTranslation();
  const s = useSortable({ id: task.id, disabled: overlay });
  return (
    <div
      ref={s.setNodeRef}
      style={{ transform: s.transform ? `translate3d(${s.transform.x}px, ${s.transform.y}px, 0)` : undefined, transition: s.transition }}
      {...s.attributes}
      {...s.listeners}
      onClick={() => !overlay && openTask(task.id)}
      onKeyDown={(e) => {
        if (e.key === "Enter") openTask(task.id);
        else s.listeners?.onKeyDown?.(e);
      }}
      aria-label={task.title}
      aria-roledescription={t("kanban.drag")}
      className={clsx(
        "cursor-grab touch-none rounded-lg border border-zinc-200 bg-white p-2.5 text-sm select-none dark:border-zinc-700 dark:bg-zinc-900",
        s.isDragging && !overlay && "opacity-40",
        overlay && "shadow-lg",
      )}
    >
      <p className="font-medium">{task.title}</p>
      <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
        <PriorityBadge priority={task.priority} />
        {task.origin === "ai" && <AiBadge />}
        <DueLabel task={task} />
        {task.subtask_total > 0 && (
          <span className="flex items-center gap-0.5 text-xs text-zinc-500"><ListChecks size={12} aria-hidden /> {task.subtask_done}/{task.subtask_total}</span>
        )}
        {task.tags.map((x) => <span key={x} className="text-xs text-zinc-500">#{x}</span>)}
      </div>
    </div>
  );
}

function Column({ col, tasks, menu }: { col: KanbanColumn; tasks: Task[]; menu: React.ReactNode }) {
  const { t } = useTranslation();
  const { setNodeRef, isOver } = useDroppable({ id: "col:" + col.id });
  return (
    <section aria-label={colName(col, t)} className="flex w-72 shrink-0 flex-col rounded-xl bg-zinc-100/70 dark:bg-zinc-900/60">
      <header className="flex items-center gap-2 px-3 pt-2.5 pb-1.5">
        <h3 className="truncate text-sm font-semibold">{colName(col, t)}</h3>
        <span className="text-xs text-zinc-500">{tasks.length}</span>
        <button type="button" aria-label={t("kanban.addTask")} title={t("kanban.addTask")} onClick={() => openNewTask({ project_id: col.project_id, status: col.status_key })} className="ml-auto rounded-md p-1 text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-800">
          <Plus size={14} />
        </button>
        {menu}
      </header>
      <SortableContext items={tasks.map((x) => x.id)} strategy={verticalListSortingStrategy}>
        <div ref={setNodeRef} className={clsx("flex min-h-16 flex-1 flex-col gap-2 rounded-b-xl px-2 pb-2", isOver && "bg-indigo-50 dark:bg-indigo-950/30")}>
          {tasks.map((x) => <Card key={x.id} task={x} />)}
          {tasks.length === 0 && <p className="px-1 py-3 text-center text-xs text-zinc-400">{t("kanban.emptyColumn")}</p>}
        </div>
      </SortableContext>
    </section>
  );
}

function ColumnMenu({ col, canMove, onAction }: { col: KanbanColumn; canMove: [boolean, boolean]; onAction: (a: "rename" | "hide" | "left" | "right" | "delete") => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const name = colName(col, t);
  const item = (a: Parameters<typeof onAction>[0], label: string, disabled = false) => (
    <button type="button" role="menuitem" disabled={disabled} onClick={() => { setOpen(false); onAction(a); }} className="w-full rounded-md px-2.5 py-1.5 text-left hover:bg-zinc-100 disabled:opacity-40 dark:hover:bg-zinc-800">
      {label}
    </button>
  );
  return (
    <div className="relative">
      <button type="button" aria-haspopup="menu" aria-expanded={open} aria-label={t("kanban.columnMenu", { name })} onClick={() => setOpen(!open)} className="rounded-md p-1 text-zinc-500 hover:bg-zinc-200 dark:hover:bg-zinc-800">
        <MoreHorizontal size={14} />
      </button>
      {open && (
        <>
          <div className="fixed inset-0 z-10" onClick={() => setOpen(false)} aria-hidden />
          <div role="menu" onKeyDown={(e) => e.key === "Escape" && setOpen(false)} className="absolute right-0 z-20 mt-1 w-48 rounded-lg border border-zinc-200 bg-white p-1 text-sm shadow-md dark:border-zinc-700 dark:bg-zinc-900">
            {item("rename", t("kanban.rename"))}
            {item("left", t("kanban.moveLeft"), !canMove[0])}
            {item("right", t("kanban.moveRight"), !canMove[1])}
            {item("hide", t("kanban.hide"))}
            {item("delete", t("kanban.deleteColumn"))}
          </div>
        </>
      )}
    </div>
  );
}

/** Tableau d'un projet : colonnes personnalisables + glisser-deposer (dnd-kit). */
export default function KanbanBoard({ projectId, filters = NO_FILTERS }: { projectId: string; filters?: BoardFilters }) {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const autoAccept = useAutoAccept();
  const [dragging, setDragging] = useState<Task | null>(null);
  const [renaming, setRenaming] = useState<KanbanColumn | null>(null);
  const [deleting, setDeleting] = useState<KanbanColumn | null>(null);
  const [adding, setAdding] = useState(false);
  const colKey = ["kanban", "columns", projectId];
  const taskKey = ["tasks", "board", projectId];
  const { data: columns = [] } = useQuery({ queryKey: colKey, queryFn: () => api.kanban.listColumns(projectId) });
  const { data: tasks = [] } = useQuery({ queryKey: taskKey, queryFn: () => api.tasks.list({ project_id: projectId, include_done: true }) });

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates, keyboardCodes: { start: ["Space"], cancel: ["Escape"], end: ["Space"] } }),
  );
  const onError = (e: unknown) => toast("error", String(e));

  const passes = (x: Task) =>
    (!filters.priority || x.priority === Number(filters.priority)) &&
    (!filters.tag || x.tags.includes(filters.tag)) &&
    (!filters.origin || x.origin === filters.origin) &&
    matchesDue(x, filters.due);
  const all = assignColumns(columns, tasks);
  const byCol = new Map([...all].map(([id, list]) => [id, sortCards(list.filter(passes), filters.sort)]));
  // La visibilite de « Proposee » depend des taches reelles, pas du filtre.
  const shown = visibleColumns(columns, all, autoAccept);
  const hiddenCols = columns.filter((c) => c.hidden);

  const move = useMutation({
    mutationFn: (a: { id: string; column_id: string; position?: number }) => api.tasks.move(a.id, { column_id: a.column_id, position: a.position }),
    onError,
  });
  const colMut = useMutation({ mutationFn: (fn: () => Promise<unknown>) => fn(), onError });

  const onDragEnd = (e: DragEndEvent) => {
    setDragging(null);
    const { active, over } = e;
    if (!over) return;
    const id = String(active.id);
    const overId = String(over.id);
    const task = tasks.find((x) => x.id === id);
    if (!task) return;
    let target: KanbanColumn | undefined;
    let overCard: string | null = null;
    if (overId.startsWith("col:")) target = columns.find((c) => c.id === overId.slice(4));
    else {
      target = columns.find((c) => byCol.get(c.id)?.some((x) => x.id === overId));
      overCard = overId;
    }
    if (!target) return;
    const list = byCol.get(target.id) ?? [];
    const sameCol = list.some((x) => x.id === id);
    if (sameCol && (overCard === id || (filters.sort !== "manual" && !overCard))) return;
    // Tri automatique actif : seule la colonne change, la position reste automatique.
    const position = filters.sort === "manual" ? dropPosition(list, id, overCard) : undefined;
    if (sameCol && position === undefined) return;
    qc.setQueryData<Task[]>(taskKey, (old) =>
      old?.map((x) => (x.id === id ? { ...x, column_id: target!.id, status: target!.status_key as TaskStatus, position: position ?? x.position } : x)),
    );
    move.mutate({ id, column_id: target.id, position });
  };

  const reorder = (col: KanbanColumn, dir: -1 | 1) => {
    const ids = columns.map((c) => c.id);
    const i = ids.indexOf(col.id);
    [ids[i], ids[i + dir]] = [ids[i + dir], ids[i]];
    colMut.mutate(() => api.kanban.reorderColumns(projectId, ids));
  };

  return (
    <div className="flex flex-col gap-3">
      <DndContext sensors={sensors} collisionDetection={closestCorners} onDragStart={(e: DragStartEvent) => setDragging(tasks.find((x) => x.id === e.active.id) ?? null)} onDragEnd={onDragEnd} onDragCancel={() => setDragging(null)}>
        <div className="flex items-start gap-3 overflow-x-auto pb-3">
          {shown.map((c) => {
            const idx = columns.findIndex((x) => x.id === c.id);
            return (
              <Column
                key={c.id}
                col={c}
                tasks={byCol.get(c.id) ?? []}
                menu={
                  <ColumnMenu
                    col={c}
                    canMove={[idx > 0, idx < columns.length - 1]}
                    onAction={(a) => {
                      if (a === "rename") setRenaming(c);
                      else if (a === "delete") setDeleting(c);
                      else if (a === "hide") colMut.mutate(() => api.kanban.setColumnHidden(c.id, true));
                      else reorder(c, a === "left" ? -1 : 1);
                    }}
                  />
                }
              />
            );
          })}
          <div className="flex w-40 shrink-0 flex-col gap-2">
            <Button size="sm" onClick={() => setAdding(true)}><Plus size={14} /> {t("kanban.addColumn")}</Button>
            {hiddenCols.length > 0 && (
              <div className="rounded-lg border border-dashed border-zinc-300 p-2 text-xs dark:border-zinc-700">
                <p className="mb-1 text-zinc-500">{t("kanban.hiddenColumns")}</p>
                {hiddenCols.map((c) => (
                  <button key={c.id} type="button" onClick={() => colMut.mutate(() => api.kanban.setColumnHidden(c.id, false))} aria-label={t("kanban.show", { name: colName(c, t) })} className="flex w-full items-center gap-1.5 rounded px-1 py-1 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800">
                    <Eye size={12} aria-hidden /> <span className="truncate">{colName(c, t)}</span>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>
        <DragOverlay>{dragging && <Card task={dragging} overlay />}</DragOverlay>
      </DndContext>

      <ColumnNameDialog
        open={!!renaming}
        title={t("kanban.rename")}
        initial={renaming ? colName(renaming, t) : ""}
        onClose={() => setRenaming(null)}
        onSubmit={(name) => {
          const c = renaming!;
          setRenaming(null);
          colMut.mutate(() => api.kanban.renameColumn(c.id, name === t(`status.${c.status_key}`) ? null : name));
        }}
      />
      <ColumnNameDialog
        open={adding}
        title={t("kanban.newColumn")}
        initial=""
        withStatus
        onClose={() => setAdding(false)}
        onSubmit={(name, status) => {
          setAdding(false);
          colMut.mutate(() => api.kanban.createColumn(projectId, name, status));
        }}
      />
      <Dialog
        open={!!deleting}
        onClose={() => setDeleting(null)}
        title={t("kanban.deleteColumn")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setDeleting(null)}>{t("common.cancel")}</Button>
            <Button
              variant="danger"
              onClick={() => {
                const c = deleting!;
                setDeleting(null);
                colMut.mutate(() => api.kanban.deleteColumn(c.id));
              }}
            >
              {t("common.delete")}
            </Button>
          </>
        }
      >
        <p className="text-sm">{deleting && t("kanban.deleteConfirm", { name: colName(deleting, t) })}</p>
      </Dialog>
    </div>
  );
}

function ColumnNameDialog({ open, title, initial, withStatus, onClose, onSubmit }: {
  open: boolean; title: string; initial: string; withStatus?: boolean; onClose: () => void; onSubmit: (name: string, status: TaskStatus) => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onClose={onClose} title={title}>
      {open && <NameForm initial={initial} withStatus={withStatus} onClose={onClose} onSubmit={onSubmit} />}
    </Dialog>
  );
}

function NameForm({ initial, withStatus, onClose, onSubmit }: {
  initial: string; withStatus?: boolean; onClose: () => void; onSubmit: (name: string, status: TaskStatus) => void;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(initial);
  const [status, setStatus] = useState<TaskStatus>("todo");
  return (
    <form className="flex flex-col gap-3" onSubmit={(e) => { e.preventDefault(); if (name.trim()) onSubmit(name.trim(), status); }}>
      <Input label={t("kanban.columnName")} autoFocus value={name} onChange={(e) => setName(e.target.value)} />
      {withStatus && (
        <div>
          <Select label={t("kanban.linkedStatus")} value={status} onChange={(e) => setStatus(e.target.value as TaskStatus)}>
            {TASK_STATUSES.map((s) => <option key={s} value={s}>{t(`status.${s}`)}</option>)}
          </Select>
          <p className="mt-1 text-xs text-zinc-500">{t("kanban.linkedStatusHint")}</p>
        </div>
      )}
      <div className="flex justify-end gap-2">
        <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        <Button variant="primary" type="submit" disabled={!name.trim()}>{t("common.save")}</Button>
      </div>
    </form>
  );
}
