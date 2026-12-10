import clsx from "clsx";
import { useTranslation } from "react-i18next";
import type { Priority } from "../../lib/api";

// Seules P1 et P2 se signalent : une ligne de tache reste calme par defaut.
const styles: Record<number, string> = {
  1: "text-red-700 dark:text-red-400",
  2: "text-amber-700 dark:text-amber-400",
  3: "text-ink-3",
  4: "text-ink-3",
};

/** P1..P4 : le texte porte l'information, la couleur n'est qu'un renfort. */
export function PriorityBadge({ priority }: { priority: Priority | number }) {
  const { t } = useTranslation();
  return (
    <span title={t(`priority.${priority}`)} className={clsx("inline-flex w-5 justify-end font-mono text-xs tabular-nums", styles[priority])}>
      P{priority}
    </span>
  );
}

export function ProjectDot({ color, className }: { color: string; className?: string }) {
  return <span aria-hidden className={clsx("inline-block size-2.5 shrink-0 rounded-full", className)} style={{ backgroundColor: color }} />;
}
