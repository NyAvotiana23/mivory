// Fenetre principale. Les chantiers ajoutent leurs routes ICI (edition additive) et remplacent les
// pages placeholder des dossiers src/features/*.
import { HashRouter, Navigate, Route, Routes, useNavigate } from "react-router";
import { ToastContainer } from "../../components/ui";
import { EVT, useInvalidateOnDataChanged, useTauriEvent } from "../../lib/events";
import { useAppearance } from "../../lib/theme";
import { Sidebar } from "./Sidebar";
import TodayPage from "../../features/dashboard/TodayPage";
import DashboardPage from "../../features/dashboard/DashboardPage";
import PlanningPage from "../../features/planning/PlanningPage";
import KanbanPage from "../../features/kanban/KanbanPage";
import AudioLibraryPage from "../../features/audio-library/AudioLibraryPage";
import SearchPage from "../../features/notes/SearchPage";
import NotePage from "../../features/notes/NotePage";
import SettingsPage from "../../features/settings/SettingsPage";
import OnboardingPage from "../../features/onboarding/OnboardingPage";
import ProjectPage from "../../features/projects/ProjectPage";
import TrashPage from "../../features/notes/TrashPage";
import { TaskHost } from "../../features/tasks/TaskHost";
import { CommandPalette } from "../../features/search/CommandPalette";
import { useStartupChecks } from "../../features/settings/useStartup";

function Shell() {
  const navigate = useNavigate();
  useAppearance();
  useInvalidateOnDataChanged();
  useStartupChecks();
  // Le backend (tray, raccourcis) demande une route : open_main(app, Some("/settings")).
  useTauriEvent<string>(EVT.navigate, (route) => navigate(route));


  return (
    <div className="flex h-full">
      <Sidebar />
      <main className="min-w-0 flex-1 overflow-auto">
        <Routes>
          <Route path="/" element={<Navigate to="/today" replace />} />
          <Route path="/today" element={<TodayPage />} />
          <Route path="/dashboard" element={<DashboardPage />} />
          <Route path="/planning" element={<PlanningPage />} />
          <Route path="/kanban" element={<KanbanPage />} />
          <Route path="/audio" element={<AudioLibraryPage />} />
          <Route path="/search" element={<SearchPage />} />
          <Route path="/projects/:id/*" element={<ProjectPage />} />
          <Route path="/notes/:id" element={<NotePage />} />
          <Route path="/trash" element={<TrashPage />} />
          <Route path="/settings/*" element={<SettingsPage />} />
          <Route path="/onboarding" element={<OnboardingPage />} />
          <Route path="*" element={<Navigate to="/today" replace />} />
        </Routes>
      </main>
      <TaskHost />
      <CommandPalette />
      <ToastContainer />
    </div>
  );
}

export function MainApp() {
  return (
    <HashRouter>
      <Shell />
    </HashRouter>
  );
}
