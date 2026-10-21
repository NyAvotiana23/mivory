import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { api } from "../../lib/api";
import { Button, Dialog, Input, Textarea, toast } from "../../components/ui";
import { ColorPicker, PROJECT_COLORS } from "./projectUi";

export function CreateProjectDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [color, setColor] = useState(PROJECT_COLORS[0]);

  const create = useMutation({
    mutationFn: () => api.projects.create({ name, color, description }),
    onSuccess: (p) => {
      qc.invalidateQueries({ queryKey: ["projects"] });
      setName("");
      setDescription("");
      onClose();
      navigate(`/projects/${p.id}`);
    },
    onError: (e) => toast("error", String(e)),
  });

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={t("projects.create.title")}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" disabled={!name.trim() || create.isPending} onClick={() => create.mutate()}>
            {t("common.create")}
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim()) create.mutate();
        }}
      >
        <Input label={t("common.name")} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("projects.create.namePlaceholder")} autoFocus maxLength={80} />
        <div className="flex flex-col gap-1">
          <span className="text-xs font-medium text-zinc-600 dark:text-zinc-400">{t("common.color")}</span>
          <ColorPicker value={color} onChange={setColor} label={t("common.color")} />
        </div>
        <Textarea label={t("common.description")} value={description} onChange={(e) => setDescription(e.target.value)} rows={3} />
      </form>
    </Dialog>
  );
}
