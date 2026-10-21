// Parametres > Donnees : sauvegarde / restauration (F-SET-09), dossier audio (F-AUD-08), dossiers utiles.
import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { open, save } from "@tauri-apps/plugin-dialog";
import { relaunch } from "@tauri-apps/plugin-process";
import { Archive, FolderOpen, HardDriveDownload, RotateCcw } from "lucide-react";
import { api } from "../../lib/api";
import { Button, Checkbox, Dialog, toast } from "../../components/ui";
import { formatDateTime } from "../../lib/dates";
import { Row, Section, errMsg, useSettingEntries } from "./settingsUi";

type Pending = { kind: "restore"; path: string } | { kind: "move"; path: string } | null;

export function DataSection() {
  const { t } = useTranslation();
  const qc = useQueryClient();
  const { value } = useSettingEntries();
  const { data: info } = useQuery({ queryKey: ["settings", "runtime"], queryFn: api.app.runtimeInfo });
  const [includeAudio, setIncludeAudio] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending>(null);

  const run = async (name: string, fn: () => Promise<void>) => {
    setBusy(name);
    try {
      await fn();
    } catch (e) {
      toast("error", errMsg(e));
    } finally {
      setBusy(null);
    }
  };

  const quickBackup = () =>
    run("quick", async () => {
      await api.app.backupNow();
      qc.invalidateQueries({ queryKey: ["settings"] });
      toast("success", t("settings.data.backupDone"));
    });

  const zipBackup = () =>
    run("zip", async () => {
      const stamp = new Date().toISOString().slice(0, 10).replace(/-/g, "");
      const path = await save({ defaultPath: `ai-note-backup-${stamp}.zip`, filters: [{ name: "ZIP", extensions: ["zip"] }] });
      if (!path) return;
      await api.data.backupCreate(path, includeAudio);
      toast("success", t("settings.data.zipDone"));
    });

  const pickRestore = async () => {
    const path = await open({ multiple: false, filters: [{ name: "ZIP", extensions: ["zip"] }] });
    if (typeof path === "string") setPending({ kind: "restore", path });
  };
  const pickMove = async () => {
    const path = await open({ directory: true, multiple: false });
    if (typeof path === "string") setPending({ kind: "move", path });
  };

  const confirm = () => {
    const p = pending;
    setPending(null);
    if (!p) return;
    if (p.kind === "restore") {
      run("restore", async () => {
        await api.data.backupRestore(p.path); // valide le zip ; appliquee au redemarrage
        await relaunch();
      });
    } else {
      run("move", async () => {
        const r = await api.audio.moveDir(p.path);
        qc.invalidateQueries({ queryKey: ["settings"] });
        qc.invalidateQueries({ queryKey: ["notes"] });
        toast(r.missing ? "warning" : "success", t("settings.data.moveDone", { moved: r.moved, missing: r.missing }));
      });
    }
  };

  const lastBackup = value<string>("backup.last_db_backup", "");

  return (
    <>
      <Section title={t("settings.data.backup")} description={t("settings.data.backupHint")}>
        <Row label={t("settings.data.quick")} hint={lastBackup ? t("settings.data.last", { date: formatDateTime(lastBackup) }) : t("settings.data.never")}>
          <Button onClick={quickBackup} disabled={busy !== null}><HardDriveDownload size={14} aria-hidden /> {t("settings.data.quickBtn")}</Button>
        </Row>
        <Row label={t("settings.data.zip")} hint={t("settings.data.zipHint")}>
          <Checkbox label={t("settings.data.includeAudio")} checked={includeAudio} onChange={(e) => setIncludeAudio(e.target.checked)} />
          <Button onClick={zipBackup} disabled={busy !== null}><Archive size={14} aria-hidden /> {busy === "zip" ? t("common.loading") : t("settings.data.zipBtn")}</Button>
        </Row>
        <Row label={t("settings.data.restore")} hint={t("settings.data.restoreHint")}>
          <Button onClick={pickRestore} disabled={busy !== null}><RotateCcw size={14} aria-hidden /> {t("settings.data.restoreBtn")}</Button>
        </Row>
      </Section>

      <Section title={t("settings.data.audioDir")} description={t("settings.data.audioDirHint")}>
        <Row label={t("settings.data.currentDir")} hint={<span className="font-mono break-all">{info?.audio_dir}</span>}>
          <Button onClick={pickMove} disabled={busy !== null}>{busy === "move" ? t("settings.data.moving") : t("settings.data.moveBtn")}</Button>
        </Row>
      </Section>

      <Section title={t("settings.data.folders")}>
        {(["data", "logs", "audio", "backups"] as const).map((k) => (
          <Row key={k} label={t(`settings.data.folder.${k}`)}>
            <Button onClick={() => api.app.openFolder(k).catch((e) => toast("error", errMsg(e)))}>
              <FolderOpen size={14} aria-hidden /> {t("settings.data.open")}
            </Button>
          </Row>
        ))}
      </Section>

      <Dialog
        open={pending !== null}
        onClose={() => setPending(null)}
        title={pending?.kind === "restore" ? t("settings.data.restoreConfirmTitle") : t("settings.data.moveConfirmTitle")}
        footer={
          <>
            <Button onClick={() => setPending(null)}>{t("common.cancel")}</Button>
            <Button variant="primary" onClick={confirm}>{t("common.confirm")}</Button>
          </>
        }
      >
        <p className="text-sm">{pending?.kind === "restore" ? t("settings.data.restoreConfirm") : t("settings.data.moveConfirm")}</p>
        <p className="mt-2 font-mono text-xs break-all text-zinc-500">{pending?.path}</p>
      </Dialog>
    </>
  );
}
