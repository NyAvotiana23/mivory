import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Trash2, Undo2 } from "lucide-react";
import { api } from "../../lib/api";
import { trashDaysLeft } from "../../lib/dates";
import { Button, Dialog, EmptyState, toast } from "../../components/ui";
import { NoteRow } from "./noteUi";

/** Jours ecoules depuis la suppression (jamais de purge auto : L-06). */
const daysIn = (deletedAt: string) => 30 - trashDaysLeft(deletedAt);

export default function TrashPage() {
  const { t } = useTranslation();
  const [confirm, setConfirm] = useState(false);
  const { data: notes = [], isLoading } = useQuery({ queryKey: ["notes", "trash"], queryFn: () => api.notes.list({ trashed: true }) });
  const restore = useMutation({
    mutationFn: (id: string) => api.notes.restore(id),
    onSuccess: () => toast("success", t("trash.restored")),
    onError: (e) => toast("error", String(e)),
  });
  const empty = useMutation({
    mutationFn: api.notes.emptyTrash,
    onSuccess: (r) => {
      setConfirm(false);
      toast("success", t("trash.done", { notes: r.notes, audio: r.audio_files }));
    },
    onError: (e) => toast("error", String(e)),
  });

  return (
    <div className="mx-auto max-w-3xl px-6 pt-5 pb-8">
      <div className="flex items-center gap-3">
        <h1 className="text-xl font-semibold">{t("trash.title")}</h1>
        <Button variant="danger" size="sm" className="ml-auto" disabled={notes.length === 0} onClick={() => setConfirm(true)}>
          <Trash2 size={14} /> {t("trash.emptyAction")}
        </Button>
      </div>
      <p className="mt-1 text-sm text-zinc-500">{t("trash.hint")}</p>
      <div className="mt-4">
        {isLoading ? null : notes.length === 0 ? (
          <EmptyState icon={<Trash2 size={28} aria-hidden />} title={t("trash.empty")} />
        ) : (
          notes.map((n) => {
            const d = n.deleted_at ? daysIn(n.deleted_at) : 0;
            return (
              <div key={n.id}>
                <NoteRow
                  note={n}
                  trailing={
                    <div className="flex items-center gap-3">
                      <span className="text-xs text-zinc-500">{d <= 0 ? t("trash.daysInTrashToday") : t("trash.daysInTrash", { count: d })}</span>
                      <Button size="sm" onClick={() => restore.mutate(n.id)}><Undo2 size={14} /> {t("trash.restore")}</Button>
                    </div>
                  }
                />
              </div>
            );
          })
        )}
      </div>
      <Dialog
        open={confirm}
        onClose={() => setConfirm(false)}
        title={t("trash.confirmTitle")}
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirm(false)}>{t("common.cancel")}</Button>
            <Button variant="danger" disabled={empty.isPending} onClick={() => empty.mutate()}>{t("trash.confirm")}</Button>
          </>
        }
      >
        <p className="text-sm">{t("trash.confirmBody", { count: notes.length })}</p>
      </Dialog>
    </div>
  );
}
