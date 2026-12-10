import i18n from "../../i18n";
import { api, errMsg } from "../../lib/api";
import { toast } from "../../components/ui";

/** Demande un fichier de destination puis exporte une note ou un projet entier en Markdown. */
export async function exportMarkdown(target: { note_id?: string; project_id?: string }, name: string) {
  try {
    const dest = await api.dialog.save(`${name.replace(/[\\/:*?"<>|]/g, "_") || "note"}.md`, { name: "Markdown", extensions: ["md"] });
    if (!dest) return;
    const path = await api.notes.exportMarkdown(dest, target);
    toast("success", i18n.t("notes.exported", { path }));
  } catch (e) {
    toast("error", errMsg(e));
  }
}
