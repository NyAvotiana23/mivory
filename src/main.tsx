import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClientProvider } from "@tanstack/react-query";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import "./index.css";
import "./i18n";
import { queryClient } from "./lib/queryClient";
import { MainApp } from "./windows/main/App";
import { WidgetApp } from "./windows/widget/WidgetApp";
import { QuickNoteApp } from "./windows/quick-note/QuickNoteApp";
import { RecBannerApp } from "./windows/rec-banner/RecBannerApp";

// Un seul index.html : l'application affichee depend du label de la fenetre Tauri.
const label = getCurrentWebviewWindow().label;
if (label === "widget" || label === "rec-banner") document.documentElement.classList.add("transparent");

const apps: Record<string, React.ComponentType> = {
  main: MainApp,
  widget: WidgetApp,
  "quick-note": QuickNoteApp,
  "rec-banner": RecBannerApp,
};
const App = apps[label] ?? MainApp;

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </React.StrictMode>,
);
