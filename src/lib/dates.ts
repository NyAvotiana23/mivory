// Dates : les dates metier sont 'YYYY-MM-DD' (locales), les horodatages sont RFC3339 UTC.
import i18n from "../i18n";

const pad = (n: number) => String(n).padStart(2, "0");

export function toISODate(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}
export const todayISO = () => toISODate(new Date());

export function addDays(iso: string, n: number): string {
  const d = parseISODate(iso);
  d.setDate(d.getDate() + n);
  return toISODate(d);
}

/** Lundi de la semaine contenant `iso`. */
export function weekStart(iso: string): string {
  const dow = (parseISODate(iso).getDay() + 6) % 7;
  return addDays(iso, -dow);
}

/** 'YYYY-MM-DD' -> Date locale (midi, evite les decalages DST). */
export function parseISODate(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(y, m - 1, d, 12);
}

const loc = () => (i18n.language === "en" ? "en-GB" : "fr-FR");

export function formatDate(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = iso.length === 10 ? parseISODate(iso) : new Date(iso);
  return d.toLocaleDateString(loc(), { day: "numeric", month: "short", year: "numeric" });
}

export function formatDateTime(ts: string | null | undefined): string {
  if (!ts) return "";
  return new Date(ts).toLocaleString(loc(), { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

export function formatDuration(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${pad(Math.floor(s / 60))}:${pad(s % 60)}`;
}

/** Jours restants avant purge de la corbeille (information uniquement : pas de purge auto). */
export function trashDaysLeft(deletedAt: string, days = 30): number {
  const elapsed = (Date.now() - new Date(deletedAt).getTime()) / 86_400_000;
  return Math.max(0, Math.ceil(days - elapsed));
}

/** Date courte pour les axes et les compteurs : « 3 nov. ». */
export function formatDayShort(iso: string): string {
  return parseISODate(iso).toLocaleDateString(loc(), { day: "numeric", month: "short" });
}
