import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import type { Entity } from "./queryClient";
import type { NoteStatus } from "./api";

// Noms d'evenements fixes (contrat).
export const EVT = {
  recording: "recording://state",
  noteStatus: "note://status",
  dataChanged: "data://changed",
  toast: "toast://show",
  navigate: "navigate://to",
} as const;

export interface RecordingState {
  state: "idle" | "recording";
  started_at_ms: number;
  elapsed_ms: number;
  level: number;
  project_id: string | null;
  warning_near_max: boolean;
}
export interface NoteStatusEvent { note_id: string; status: NoteStatus }
export interface DataChanged { entity: Entity }
export interface ToastEvent { kind: "info" | "success" | "error" | "warning"; message: string; note_id?: string }

/** Ecoute un evenement pendant la vie du composant. */
export function useTauriEvent<T>(event: string, handler: (payload: T) => void) {
  useEffect(() => {
    let un: UnlistenFn | undefined;
    let cancelled = false;
    listen<T>(event, (e) => handler(e.payload)).then((u) => (cancelled ? u() : (un = u)));
    return () => {
      cancelled = true;
      un?.();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [event]);
}

/** Invalide les requetes dont la cle racine est l'entite modifiee (a monter une fois par fenetre). */
export function useInvalidateOnDataChanged() {
  const qc = useQueryClient();
  useTauriEvent<DataChanged>(EVT.dataChanged, ({ entity }) => {
    qc.invalidateQueries({ queryKey: [entity] });
    // Les listes de projets portent des compteurs de notes/taches ; les tableaux de bord melangent tout.
    if (entity === "notes" || entity === "tasks") qc.invalidateQueries({ queryKey: ["dashboard"] });
  });
}
