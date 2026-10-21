import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Pause, Play } from "lucide-react";
import WaveSurfer from "wavesurfer.js";
import { convertFileSrc } from "@tauri-apps/api/core";
import { formatDuration } from "../../lib/dates";
import { Button } from "../../components/ui";

const RATES = [0.75, 1, 1.25, 1.5, 2];

/** Lecteur audio : forme d'onde cliquable (progression), lecture/pause, vitesse 0,75x-2x. */
export function AudioPlayer({ path }: { path: string }) {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  const ws = useRef<WaveSurfer | null>(null);
  const [playing, setPlaying] = useState(false);
  const [time, setTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [rate, setRate] = useState(1);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    if (!box.current) return;
    setFailed(false);
    setPlaying(false);
    setTime(0);
    const dark = document.documentElement.classList.contains("dark");
    const w = WaveSurfer.create({
      container: box.current,
      url: convertFileSrc(path),
      height: 56,
      waveColor: dark ? "#52525b" : "#a1a1aa",
      progressColor: dark ? "#818cf8" : "#4f46e5",
      cursorColor: dark ? "#e4e4e7" : "#27272a",
      barWidth: 2,
      barGap: 2,
      barRadius: 2,
    });
    ws.current = w;
    w.on("ready", (d) => setDuration(d));
    w.on("timeupdate", (s) => setTime(s));
    w.on("play", () => setPlaying(true));
    w.on("pause", () => setPlaying(false));
    w.on("finish", () => setPlaying(false));
    w.on("error", () => setFailed(true));
    return () => {
      w.destroy();
      ws.current = null;
    };
  }, [path]);

  useEffect(() => {
    ws.current?.setPlaybackRate(rate, true);
  }, [rate, path]);

  return (
    <div className="flex flex-col gap-2">
      <div ref={box} className="min-h-14 w-full" aria-label={t("notes.listen")} />
      {failed && <p role="alert" className="text-sm text-red-600 dark:text-red-400">{t("notes.audioMissing")}</p>}
      <div className="flex items-center gap-3">
        <Button variant="primary" size="sm" onClick={() => ws.current?.playPause()} aria-label={playing ? t("notes.pause") : t("notes.play")}>
          {playing ? <Pause size={14} /> : <Play size={14} />} {playing ? t("notes.pause") : t("notes.play")}
        </Button>
        <span className="text-xs tabular-nums text-zinc-500" aria-label="timer">
          {formatDuration(time * 1000)} / {formatDuration(duration * 1000)}
        </span>
        <label className="ml-auto flex items-center gap-1.5 text-xs text-zinc-500">
          {t("notes.speed")}
          <select
            value={rate}
            onChange={(e) => setRate(Number(e.target.value))}
            className="rounded-md border border-zinc-300 bg-white px-1.5 py-1 text-xs text-zinc-900 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
          >
            {RATES.map((r) => <option key={r} value={r}>{r}×</option>)}
          </select>
        </label>
      </div>
    </div>
  );
}
