/**
 * App — provider tree + route table.
 *
 * Providers wrap routes (not individual pages) so any component anywhere
 * can useQuery / useNavigate / <Link>.
 */
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

import { AppShell } from "@/components/layout/AppShell";
import { ToastProvider } from "@/components/ui/toast";
import { useStoredTheme } from "@/lib/theme";
import { DashboardPage } from "@/pages/Dashboard";
import { ProjectsPage } from "@/pages/Projects";
import { TasksPage } from "@/pages/Tasks";
import { TaskDetailPage } from "@/pages/TaskDetail";
import { ReportsPage } from "@/pages/Reports";
import { SettingsPage } from "@/pages/Settings";

/**
 * One QueryClient per app. `retry: 1` keeps failed GETs from hammering
 * the local backend while still recovering from a one-off blip; the
 * dashboard indicator also has its own explicit Retry button
 * (docs/FRONTEND_ARCHITECTURE.md §3: GETs retry once, mutations never
 * auto-retry).
 */
const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      refetchOnWindowFocus: true,
    },
  },
});

/** Applies the stored theme on startup (anti-flash dark default). */
function ThemeBootstrap() {
  useStoredTheme();
  return <AppContent />;
}

function AppContent() {
  return (
    <BrowserRouter>
      <Routes>
        {/* AppShell is the layout route: pages render into its <Outlet>. */}
        <Route element={<AppShell />}>
          <Route index element={<DashboardPage />} />
          <Route path="projects" element={<ProjectsPage />} />
          <Route path="tasks" element={<TasksPage />} />
          <Route path="tasks/:taskId" element={<TaskDetailPage />} />
          <Route path="reports" element={<ReportsPage />} />
          <Route path="settings" element={<SettingsPage />} />
          {/* Unknown URL → dashboard (keeps the shell mounted; the app is
              single-user/local, so there's no need for a custom 404 page). */}
          <Route path="*" element={<Navigate to="/" replace />} />
        </Route>
      </Routes>
    </BrowserRouter>
  );
}

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <ThemeBootstrap />
      </ToastProvider>
    </QueryClientProvider>
  );
}
