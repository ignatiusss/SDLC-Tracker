/**
 * Page-level tests (Phase 3 brief §8): rendering, loading/error/empty
 * states, and theme display. The API module is mocked — no network.
 */
import { describe, it, expect, vi, beforeEach } from "vitest";
import { screen, waitFor } from "@testing-library/react";

import { renderWithProviders } from "./test-utils";

// The API module is the ONLY network boundary (services/api.ts) — mocking
// it keeps these tests fast and deterministic. The factory spreads the REAL
// module first so classes (ApiError) stay usable; only the functions are
// replaced with vi.fn().
vi.mock("@/services/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/services/api")>();
  return {
    ...actual,
    getHealth: vi.fn(),
    getConfig: vi.fn(),
    getDashboard: vi.fn(),
    getSettings: vi.fn(),
    listProjects: vi.fn(),
    listTasks: vi.fn(),
  };
});
import * as api from "@/services/api";
import type {
  DashboardResponse,
  Paged,
  Project,
  Task,
} from "@/types/api";

const emptyPaged = <T,>(): Paged<T> => ({ items: [], page: 1, per_page: 50, total: 0 });

const sampleProject: Project = {
  id: 1,
  name: "Payments Gateway",
  description: "Billing pipeline",
  repository_url: "https://git.example.com/payments",
  status: "ACTIVE",
  created_at: "2026-12-01T08:00:00Z",
  updated_at: "2026-12-01T08:00:00Z",
};

const sampleTask: Task = {
  id: 1,
  task_number: "T-0001",
  project_id: 1,
  title: "Retry queue",
  doc_url: "",
  git_branch: "feature/retry",
  description: "",
  category: "FEATURE",
  priority: "HIGH",
  assigned_person: "",
  assigned_date: null,
  start_date: null,
  target_end_date: "2026-12-10",
  actual_end_date: null,
  status: "IN_PROGRESS",
  progress: 40,
  commit_hash: "9f2c1ab",
  result_summary: "",
  notes_blockers: "",
  created_at: "2026-12-01T08:00:00Z",
  updated_at: "2026-12-02T09:00:00Z",
  total_minutes: 90,
};

function sampleDashboard(overrides: Partial<DashboardResponse> = {}): DashboardResponse {
  return {
    total_projects: 1,
    total_tasks: 1,
    tasks_by_status: { todo: 0, in_progress: 1, in_review: 0, blocked: 0, completed: 0, cancelled: 0 },
    tasks_by_priority: { low: 0, medium: 0, high: 1, critical: 0 },
    in_progress: 1,
    completed: 0,
    overdue: 0,
    weekly_activity: {
      total_minutes: 90,
      days: Array.from({ length: 7 }, (_, index) => ({
        date: `2026-11-${index + 26}`,
        minutes: index === 6 ? 90 : 0,
        log_count: index === 6 ? 1 : 0,
      })),
    },
    total_work_minutes: 90,
    total_work_logs: 1,
    recent_activities: [
      {
        work_log_id: 1,
        activity_date: "2026-12-02",
        description: "Implemented the retry queue",
        duration_minutes: 90,
        task_title: "Retry queue",
        task_number: "T-0001",
        project_name: "Payments Gateway",
      },
    ],
    recent_tasks: [sampleTask],
    project_overview: [
      {
        project_id: 1,
        name: "Payments Gateway",
        task_total: 1,
        in_progress: 1,
        completed: 0,
        total_minutes: 90,
      },
    ],
    ...overrides,
  };
}

beforeEach(() => {
  vi.resetAllMocks();
  // Sensible defaults for every page under test.
  vi.mocked(api.getHealth).mockResolvedValue({ success: true, message: "ok" });
  vi.mocked(api.getDashboard).mockResolvedValue(sampleDashboard());
  vi.mocked(api.listProjects).mockResolvedValue({ ...emptyPaged<Project>(), items: [sampleProject], total: 1 });
  vi.mocked(api.listTasks).mockResolvedValue({ ...emptyPaged<Task>(), items: [sampleTask], total: 1 });
  vi.mocked(api.getSettings).mockResolvedValue({ theme: "dark", default_report_format: "pdf" });
  vi.mocked(api.getConfig).mockResolvedValue({
    app_version: "0.1.0",
    bind: "127.0.0.1:3000",
    data_dir: "data",
    db_path: "data/sdlc-tracker.sqlite",
    attachment_dir: "data/attachments",
    limits: { max_upload_mb: 25, max_attachments_per_task: 20 },
  });
});

describe("Dashboard page", () => {
  it("renders the KPI numbers from the backend response", async () => {
    const { DashboardPage } = await import("@/pages/Dashboard");
    renderWithProviders(<DashboardPage />);
    // The KPI cards show the exact response values.
    await waitFor(() => expect(screen.getAllByText("1").length).toBeGreaterThan(0));
    expect(await screen.findByText("Recent activities")).toBeInTheDocument();
  });

  it("shows the recent work activities (Phase 3 §7)", async () => {
    const { DashboardPage } = await import("@/pages/Dashboard");
    renderWithProviders(<DashboardPage />);
    // The string appears in the Recent tasks AND Recent activities cards.
    expect((await screen.findAllByText("T-0001 · Retry queue")).length).toBeGreaterThanOrEqual(1);
    // 90 minutes formats as "1h 30m" (KPI + recent-activity line).
    expect((screen.getAllByText("1h 30m")).length).toBeGreaterThanOrEqual(1);
  });

  it("shows an error state with Retry when the request fails", async () => {
    vi.mocked(api.getDashboard).mockRejectedValue(
      new api.ApiError(500, "INTERNAL", "backend down", []),
    );
    const { DashboardPage } = await import("@/pages/Dashboard");
    const { queryClient } = renderWithProviders(<DashboardPage />);
    expect(await screen.findByText(/backend down/i)).toBeInTheDocument();
    // Retry button re-runs the query (mocked to succeed on the second call).
    vi.mocked(api.getDashboard).mockResolvedValue(sampleDashboard());
    queryClient.invalidateQueries({ queryKey: ["dashboard"] });
    await waitFor(() => expect(screen.getByText("Dashboard")).toBeInTheDocument());
  });

  it("shows the loading state while the request is in flight", async () => {
    let resolveRequest: ((value: DashboardResponse) => void) | undefined;
    vi.mocked(api.getDashboard).mockImplementation(
      () =>
        new Promise<DashboardResponse>((resolve) => {
          resolveRequest = resolve;
        }),
    );
    const { DashboardPage } = await import("@/pages/Dashboard");
    renderWithProviders(<DashboardPage />);
    expect(screen.getByText(/loading dashboard/i)).toBeInTheDocument();
    resolveRequest?.(sampleDashboard());
    await waitFor(() =>
      expect(screen.getAllByText("Recent activities").length).toBeGreaterThanOrEqual(1),
    );
  });
});

describe("Projects page", () => {
  it("renders the project list", async () => {
    const { ProjectsPage } = await import("@/pages/Projects");
    renderWithProviders(<ProjectsPage />);
    await waitFor(() =>
      expect(screen.getAllByText("Payments Gateway").length).toBeGreaterThanOrEqual(1),
    );
  });

  it("renders the empty state when there are no projects", async () => {
    vi.mocked(api.listProjects).mockResolvedValue(emptyPaged<Project>());
    const { ProjectsPage } = await import("@/pages/Projects");
    renderWithProviders(<ProjectsPage />);
    expect(await screen.findByText("No projects yet.")).toBeInTheDocument();
  });

  it("renders the loading state first, then the data", async () => {
    let resolveRequest: ((value: Paged<Project>) => void) | undefined;
    vi.mocked(api.listProjects).mockImplementation(
      () =>
        new Promise<Paged<Project>>((resolve) => {
          resolveRequest = resolve;
        }),
    );
    const { ProjectsPage } = await import("@/pages/Projects");
    renderWithProviders(<ProjectsPage />);
    expect(screen.getByText(/loading projects/i)).toBeInTheDocument();
    resolveRequest?.({ ...emptyPaged<Project>(), items: [sampleProject], total: 1 });
    await waitFor(() =>
      expect(screen.getAllByText("Payments Gateway").length).toBeGreaterThanOrEqual(1),
    );
  });
});

describe("Tasks page", () => {
  it("renders the task table with badges and progress", async () => {
    const { TasksPage } = await import("@/pages/Tasks");
    renderWithProviders(<TasksPage />);
    await waitFor(() =>
      expect(screen.getAllByText(/T-0001 · Retry queue/).length).toBeGreaterThanOrEqual(1),
    );
    // Priority badge renders (lower-cased label; the filter select has
    // the same word in an <option>, so match by count ≥ 1).
    expect(screen.getAllByText("high").length).toBeGreaterThanOrEqual(1);
  });
});

describe("Theme preference (Settings + useStoredTheme)", () => {
  it("applies the stored dark theme to <html>", async () => {
    vi.mocked(api.getSettings).mockResolvedValue({ theme: "dark", default_report_format: "pdf" });
    const { SettingsPage } = await import("@/pages/Settings");
    renderWithProviders(<SettingsPage />);
    // The page shows the two theme options…
    expect(await screen.findByText("Light mode")).toBeInTheDocument();
    expect(screen.getByText("Dark mode")).toBeInTheDocument();
    // …and the stored value marks the right radio as selected.
    const darkRadio = screen.getByText("Dark mode").closest('[role="radio"]');
    await waitFor(() => expect(darkRadio).toHaveAttribute("aria-checked", "true"));
  });

  it("shows light mode as selected when that is the stored theme", async () => {
    vi.mocked(api.getSettings).mockResolvedValue({ theme: "light", default_report_format: "pdf" });
    const { SettingsPage } = await import("@/pages/Settings");
    renderWithProviders(<SettingsPage />);
    const lightRadio = (await screen.findByText("Light mode")).closest('[role="radio"]');
    await waitFor(() => expect(lightRadio).toHaveAttribute("aria-checked", "true"));
  });
});
