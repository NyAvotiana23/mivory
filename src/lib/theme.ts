import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "./api";
import i18n from "../i18n";

export type Theme = "system" | "light" | "dark";

export function applyTheme(theme: Theme) {
  const dark = theme === "dark" || (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
}

/** Lit app.theme / app.ui_language et les applique (a monter dans chaque fenetre). */
export function useAppearance() {
  const { data } = useQuery({ queryKey: ["settings", "all"], queryFn: api.settings.getAll });
  const theme = ((data?.find((s) => s.key === "app.theme")?.value as Theme) ?? "system");
  const lang = (data?.find((s) => s.key === "app.ui_language")?.value as string) ?? "fr";
  useEffect(() => {
    applyTheme(theme);
    if (theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const on = () => applyTheme("system");
    mq.addEventListener("change", on);
    return () => mq.removeEventListener("change", on);
  }, [theme]);
  useEffect(() => {
    if (i18n.language !== lang) i18n.changeLanguage(lang);
    document.documentElement.lang = lang;
  }, [lang]);
}

/** Parametre simple lu depuis le cache partage. */
export function useSetting<T>(key: string, fallback: T): T {
  const { data } = useQuery({ queryKey: ["settings", "all"], queryFn: api.settings.getAll });
  const v = data?.find((s) => s.key === key)?.value;
  return (v === undefined ? fallback : v) as T;
}
