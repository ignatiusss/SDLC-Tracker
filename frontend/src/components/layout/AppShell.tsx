/**
 * AppShell — the persistent frame around every page (UI-001):
 * left sidebar with navigation, compact top bar, and a responsive
 * content container. Pages render inside <Outlet/> (React Router).
 *
 * The sidebar is a plain array of links — adding a page later means
 * adding one object there plus one route in App.tsx.
 */
import { NavLink, Outlet } from "react-router-dom";
import {
  FileBarChart,
  FolderKanban,
  LayoutDashboard,
  ListTodo,
  Settings,
  SquareCode,
} from "lucide-react";

import { cn } from "@/lib/utils";

const NAV_ITEMS = [
  { to: "/", label: "Dashboard", icon: LayoutDashboard, end: true },
  { to: "/projects", label: "Projects", icon: FolderKanban, end: false },
  { to: "/tasks", label: "Tasks", icon: ListTodo, end: false },
  { to: "/reports", label: "Reports", icon: FileBarChart, end: false },
  { to: "/settings", label: "Settings", icon: Settings, end: false },
] as const;

export function AppShell() {
  return (
    <div className="flex min-h-screen">
      {/* Sidebar */}
      <aside className="flex w-56 shrink-0 flex-col border-r bg-card">
        <div className="flex items-center gap-2 px-4 py-4">
          <div className="flex h-8 w-8 items-center justify-center rounded-md bg-primary text-primary-foreground">
            <SquareCode className="h-4 w-4" />
          </div>
          <div className="leading-tight">
            <p className="text-sm font-semibold">SDLC Tracker</p>
            <p className="text-xs text-muted-foreground">v1.1 · local</p>
          </div>
        </div>

        <nav className="flex-1 space-y-1 px-3 py-2">
          {NAV_ITEMS.map(({ to, label, icon: Icon, end }) => (
            <NavLink
              key={to}
              to={to}
              end={end}
              className={({ isActive }) =>
                cn(
                  "flex items-center gap-3 rounded-md px-3 py-2 text-sm font-medium transition-colors",
                  isActive
                    ? "bg-primary/15 text-primary"
                    : "text-muted-foreground hover:bg-accent hover:text-foreground",
                )
              }
            >
              <Icon className="h-4 w-4" />
              {label}
            </NavLink>
          ))}
        </nav>

        <p className="px-4 py-3 text-xs text-muted-foreground">
          Local-first · no cloud
        </p>
      </aside>

      {/* Main column: top bar + content */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 items-center justify-between border-b bg-card px-6">
          <h1 className="text-sm font-medium text-muted-foreground">
            Personal SDLC Tracker
          </h1>
          <span className="text-xs text-muted-foreground">
            http://localhost:5173 → http://127.0.0.1:3000
          </span>
        </header>

        {/* Responsive content container (UI-003: max width on wide screens) */}
        <main className="flex-1 overflow-x-auto p-6">
          <div className="mx-auto w-full max-w-6xl">
            <Outlet />
          </div>
        </main>
      </div>
    </div>
  );
}
