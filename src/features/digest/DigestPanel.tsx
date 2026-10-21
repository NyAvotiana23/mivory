// Apercu HTML du recapitulatif (iframe sandbox), envoi immediat (F-NOTIF-07) et journal des envois (F-NOTIF-08).
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { Eye, Send } from "lucide-react";
import { api } from "../../lib/api";
import type { Rendered } from "../../lib/api";
import { Badge, Button, toast } from "../../components/ui";
import { formatDateTime } from "../../lib/dates";

function errMsg(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

export function DigestPreviewAndSend() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const [preview, setPreview] = useState<Rendered | null>(null);

  const load = useMutation({
    mutationFn: api.digest.preview,
    onSuccess: setPreview,
    onError: (e) => toast("error", errMsg(e)),
  });
  const send = useMutation({
    mutationFn: api.digest.sendNow,
    onSuccess: (r) => {
      toast(r.status === "sent" ? "success" : "info", r.status === "sent" ? t("digest.sent") : t("digest.skippedEmpty"));
      qc.invalidateQueries({ queryKey: ["settings", "digest-log"] });
    },
    onError: (e) => {
      toast("error", errMsg(e));
      qc.invalidateQueries({ queryKey: ["settings", "digest-log"] });
    },
  });

  return (
    <div className="flex flex-col gap-3 px-4 py-3">
      <div className="flex flex-wrap gap-2">
        <Button onClick={() => load.mutate()} disabled={load.isPending}>
          <Eye size={14} aria-hidden /> {t("digest.preview")}
        </Button>
        <Button variant="primary" onClick={() => send.mutate()} disabled={send.isPending}>
          <Send size={14} aria-hidden /> {send.isPending ? t("digest.sending") : t("digest.sendNow")}
        </Button>
      </div>
      {preview && (
        <div className="flex flex-col gap-2">
          <p className="text-sm">
            <span className="text-zinc-500">{t("digest.subject")} </span>
            <span className="font-medium">{preview.subject}</span>
            {preview.is_empty && <Badge tone="amber" className="ml-2">{t("digest.empty")}</Badge>}
          </p>
          {/* sandbox="" : aucun script, aucune navigation ; le contenu vient de notre propre rendu. */}
          <iframe
            title={t("digest.previewTitle")}
            sandbox=""
            srcDoc={preview.html}
            className="h-[28rem] w-full rounded-lg border border-zinc-200 bg-white dark:border-zinc-700"
          />
        </div>
      )}
    </div>
  );
}

const tone = { sent: "green", error: "red", skipped: "neutral" } as const;

export function DigestLog() {
  const { t } = useTranslation();
  const { data = [], isLoading } = useQuery({ queryKey: ["settings", "digest-log"], queryFn: () => api.digest.logList(30) });
  if (isLoading) return null;
  if (data.length === 0) return <p className="px-4 py-3 text-sm text-zinc-500">{t("digest.logEmpty")}</p>;
  return (
    <div className="max-h-72 overflow-auto">
      <table className="w-full text-left text-sm">
        <thead className="sticky top-0 bg-white text-xs text-zinc-500 dark:bg-zinc-900">
          <tr>
            <th scope="col" className="px-4 py-2 font-medium">{t("digest.logDate")}</th>
            <th scope="col" className="px-2 py-2 font-medium">{t("digest.logStatus")}</th>
            <th scope="col" className="px-2 py-2 font-medium">{t("digest.logDetail")}</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-zinc-100 dark:divide-zinc-800">
          {data.map((e) => (
            <tr key={e.id}>
              <td className="px-4 py-2 whitespace-nowrap text-zinc-600 dark:text-zinc-400">{formatDateTime(e.sent_at)}</td>
              <td className="px-2 py-2"><Badge tone={tone[e.status]}>{t(`digest.status.${e.status}`)}</Badge></td>
              <td className="px-2 py-2 break-words">
                {e.error ? <span className="text-red-700 dark:text-red-400">{e.error}</span> : <span className="text-zinc-600 dark:text-zinc-400">{e.recipient}</span>}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
