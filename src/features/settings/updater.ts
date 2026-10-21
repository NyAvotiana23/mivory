// Mise a jour via GitHub Releases (F-DIST-05). Sans cle publique configuree (voir README), check() echoue : on ignore.
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateCheck = { status: "available"; update: Update } | { status: "uptodate" } | { status: "unavailable" };

export async function checkForUpdate(): Promise<UpdateCheck> {
  try {
    const update = await check();
    return update ? { status: "available", update } : { status: "uptodate" };
  } catch (e) {
    console.debug("updater unavailable", e);
    return { status: "unavailable" };
  }
}

export async function installAndRestart(update: Update): Promise<void> {
  await update.downloadAndInstall();
  await relaunch();
}
