import { save } from "@tauri-apps/plugin-dialog";
import i18n from "../../i18n";
import { api } from "../../lib/api";
import { toast } from "../../components/ui";

/** Demande un fichier de destination puis exporte une note ou un projet entier en Markdown. */
export async function exportMarkdown(target: { note_id?: string; project_id?: string }, name: string) {
  const dest = await save({
    defaultPath: `${name.replace(/[\\/:*?"<>|]/g, "_") || "note"}.md`,
    filters: [{ name: "Markdown", extensions: ["md"] }],
  });
  if (!dest) return;
  try {
    const path = await api.notes.exportMarkdown(dest, target);
    toast("success", i18n.t("notes.exported", { path }));
  } catch (e) {
    toast("error", String(e));
  }
}
