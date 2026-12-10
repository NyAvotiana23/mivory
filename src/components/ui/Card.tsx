import clsx from "clsx";
import type { HTMLAttributes, ReactNode } from "react";

export function Card({ className, ...rest }: HTMLAttributes<HTMLDivElement>) {
  return <div className={clsx("rounded-xl border border-line bg-surface p-4", className)} {...rest} />;
}

/**
 * Card titree : le bloc standard des pages (Aujourd'hui, tableau de bord, note).
 * `count` = compteur discret a cote du titre, `hint` = precision, `action` = bouton a droite.
 * `list` : le contenu est une liste de lignes (TaskRow, NoteRow) qui portent deja leur marge interne.
 */
export function Panel({ title, count, hint, action, list, className, children }: {
  title: string;
  count?: number;
  hint?: string;
  action?: ReactNode;
  list?: boolean;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section aria-label={title} className={clsx("rounded-xl border border-line bg-surface p-3", className)}>
      <div className="mb-1 flex min-h-7 items-center gap-2 px-2">
        <h2 className="text-sm font-medium">{title}</h2>
        {count != null && count > 0 && <span className="font-mono text-xs text-ink-3 tabular-nums">{count}</span>}
        {hint && <span className="text-xs text-ink-3">{hint}</span>}
        {action && <div className="ml-auto">{action}</div>}
      </div>
      {list ? children : <div className="px-2 pb-1">{children}</div>}
    </section>
  );
}

/** Texte vide ou secondaire a l'interieur d'un Panel. */
export const Muted = ({ children }: { children: ReactNode }) => <p className="px-2 py-3 text-sm text-ink-3">{children}</p>;

export function EmptyState({ icon, title, hint, action }: { icon?: ReactNode; title: string; hint?: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-2 px-6 py-12 text-center text-ink-3">
      {icon}
      <p className="font-medium text-ink-2">{title}</p>
      {hint && <p className="max-w-sm text-sm">{hint}</p>}
      {action}
    </div>
  );
}
