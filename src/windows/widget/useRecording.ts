import { useEffect, useState } from "react";
import { captureApi } from "../../lib/api";
import { EVT, useTauriEvent, type RecordingState } from "../../lib/events";

const IDLE: RecordingState = { state: "idle", started_at_ms: 0, elapsed_ms: 0, level: 0, project_id: null, warning_near_max: false };

/** Etat d'enregistrement temps reel (`recording://state`, ~10 Hz). */
export function useRecording(): RecordingState {
  const [s, setS] = useState<RecordingState>(IDLE);
  useEffect(() => {
    captureApi.state().then(setS).catch(() => {});
  }, []);
  useTauriEvent<RecordingState>(EVT.recording, setS);
  return s;
}

export function formatClock(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}
