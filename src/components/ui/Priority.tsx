import clsx from "clsx";
import { useTranslation } from "react-i18next";
import type { Priority } from "../../lib/api";

const styles: Record<number, string> = {
  1: "bg-red-100 text-red-800 dark:bg-red-950 dark:text-red-300",
  2: "bg-orange-100 text-orange-900 dark:bg-orange-950 dark:text-orange-300",
  3: "bg-sky-100 text-sky-800 dark:bg-sky-950 dark:text-sky-300",
  4: "bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300",
};

/** P1..P4 : le texte porte l'information, la couleur n'est qu'un renfort. */
export function PriorityBadge({ priority }: { priority: Priority | number }) {
  const { t } = useTranslation();
  return (
    <span title={t(`priority.${priority}`)} className={clsx("inline-flex rounded-md px-1.5 py-0.5 text-xs font-semibold", styles[priority])}>
      P{priority}
    </span>
  );
}

export function ProjectDot({ color, className }: { color: string; className?: string }) {
  return <span aria-hidden className={clsx("inline-block size-2.5 shrink-0 rounded-full", className)} style={{ backgroundColor: color }} />;
}
