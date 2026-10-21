import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { api, type DeleteMode, type Project } from "../../lib/api";
import { Button, Card, Checkbox, Dialog, Input, Select, Textarea, toast } from "../../components/ui";
import { ColorPicker, PROJECT_ICONS } from "./projectUi";

export default function ProjectSettingsTab({ project }: { project: Project }) {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [form, setForm] = useState(project);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [mode, setMode] = useState<"trash" | "move_to">("trash");
  const [target, setTarget] = useState("");

  useEffect(() => setForm(project), [project]);
  const { data: all = [] } = useQuery({ queryKey: ["projects", "list"], queryFn: () => api.projects.list() });
  const others = all.filter((p) => p.id !== project.id);
  useEffect(() => {
    if (!target && others.length) setTarget(others.find((p) => p.is_default)?.id ?? others[0].id);
  }, [others, target]);

  const onError = (e: unknown) => toast("error", String(e));
  const invalidate = () => qc.invalidateQueries({ queryKey: ["projects"] });

  const save = useMutation({
    mutationFn: () =>
      api.projects.update(project.id, {
        name: form.name, color: form.color, icon: form.icon, description: form.description, is_favorite: form.is_favorite,
      }),
    onSuccess: () => { invalidate(); toast("success", t("projects.settings.saved")); },
    onError,
  });
  const archive = useMutation({
    mutationFn: () => api.projects.archive(project.id, !project.is_archived),
    onSuccess: () => {
      invalidate();
      if (!project.is_archived) { toast("success", t("projects.settings.archived")); navigate("/today"); }
    },
    onError,
  });
  const del = useMutation({
    mutationFn: () => {
      const m: DeleteMode = mode === "trash" ? { mode: "trash" } : { mode: "move_to", project_id: target };
      return api.projects.delete(project.id, m);
    },
    onSuccess: () => { invalidate(); toast("success", t("projects.settings.deleted")); navigate("/today"); },
    onError,
  });

  return (
    <div className="flex max-w-xl flex-col gap-6 py-6">
      <Card className="flex flex-col gap-4">
        <h2 className="font-semibold">{t("projects.settings.general")}</h2>
        <Input label={t("common.name")} value={form.name} maxLength={80} onChange={(e) => setForm({ ...form, name: e.target.value })} />
        <div className="flex flex-col gap-1">
          <span className="text-xs font-medium text-zinc-600 dark:text-zinc-400">{t("common.color")}</span>
          <ColorPicker value={form.color} onChange={(color) => setForm({ ...form, color })} label={t("common.color")} />
        </div>
        <Select label={t("common.icon")} value={form.icon} onChange={(e) => setForm({ ...form, icon: e.target.value })}>
          {Object.keys(PROJECT_ICONS).map((i) => <option key={i} value={i}>{i}</option>)}
        </Select>
        <Textarea label={t("common.description")} value={form.description} rows={3} onChange={(e) => setForm({ ...form, description: e.target.value })} />
        <Checkbox label={t("projects.settings.favorite")} checked={form.is_favorite} onChange={(e) => setForm({ ...form, is_favorite: e.target.checked })} />
        <div>
          <Button variant="primary" disabled={!form.name.trim() || save.isPending} onClick={() => save.mutate()}>{t("common.save")}</Button>
        </div>
      </Card>

      <Card className="flex flex-col gap-3">
        <h2 className="font-semibold">{t("projects.settings.archiveTitle")}</h2>
        <p className="text-zinc-500">{project.is_default ? t("projects.settings.defaultProtected") : t("projects.settings.archiveHelp")}</p>
        <div>
          <Button disabled={project.is_default || archive.isPending} onClick={() => archive.mutate()}>
            {project.is_archived ? t("common.unarchive") : t("common.archive")}
          </Button>
        </div>
      </Card>

      <Card className="flex flex-col gap-3 border-red-300 dark:border-red-900">
        <h2 className="font-semibold text-red-700 dark:text-red-400">{t("projects.settings.deleteTitle")}</h2>
        <p className="text-zinc-500">{project.is_default ? t("projects.settings.defaultProtected") : t("projects.settings.deleteHelp")}</p>
        <div>
          <Button variant="danger" disabled={project.is_default} onClick={() => setConfirmDelete(true)}>{t("common.delete")}</Button>
        </div>
      </Card>

      <Dialog
        open={confirmDelete}
        onClose={() => setConfirmDelete(false)}
        title={t("projects.settings.deleteTitle")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirmDelete(false)}>{t("common.cancel")}</Button>
            <Button variant="danger" disabled={del.isPending || (mode === "move_to" && !target)} onClick={() => del.mutate()}>
              {t("projects.settings.deleteConfirm")}
            </Button>
          </>
        }
      >
        <fieldset className="flex flex-col gap-3">
          <legend className="mb-2 text-zinc-500">{t("projects.settings.deleteHelp")}</legend>
          <label className="flex items-center gap-2">
            <input type="radio" name="delmode" className="accent-indigo-600" checked={mode === "trash"} onChange={() => setMode("trash")} />
            {t("projects.settings.deleteTrash")}
          </label>
          <label className="flex items-center gap-2">
            <input type="radio" name="delmode" className="accent-indigo-600" checked={mode === "move_to"} onChange={() => setMode("move_to")} />
            {t("projects.settings.deleteMove")}
          </label>
          {mode === "move_to" && (
            <Select label={t("projects.settings.moveTarget")} value={target} onChange={(e) => setTarget(e.target.value)}>
              {others.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </Select>
          )}
        </fieldset>
      </Dialog>
    </div>
  );
}
