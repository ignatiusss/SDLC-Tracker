/**
 * Dashboard page — real SQLite data (Phase 2 brief §7, SRS FR-001).
 *
 * Every number comes from `GET /api/dashboard` (computed server-side —
 * the frontend never derives authoritative business metrics). Recharts
 * visualizes the same response: status pie, priority bar, 7-day
 * activity line. The page refreshes whenever project/task mutations
 * happen, because those mutations invalidate the ["dashboard"] cache.
 *
 * UI refinement (2026-12-03): the three list cards (Recent tasks,
 * Recent activities, Project overview) use a strict row hierarchy —
 * no badges may collide with titles at any viewport; progress bars are
 * consistent width/alignment; cards get a shared 1.1/1.1/1 grid.
 */
import { Link } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  AlertTriangle,
  CheckCircle2,
  Clock,
  FolderKanban,
  ListTodo,
  Timer,
} from "lucide-react";
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  Legend,
  Pie,
  PieChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";


import { getDashboard } from "@/services/api";
import type {
  ProjectOverviewItem,
  RecentActivity,
  RecentTask,
} from "@/types/api";
import { BackendStatus } from "@/components/shared/BackendStatus";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ErrorState, LoadingState } from "@/components/shared/page-states";
import {
  PriorityBadge,
  StatusBadge,
} from "@/components/shared/task-badges";

/** Fixed palette for the status pie (theme-neutral, works light + dark). */
const STATUS_COLORS: Record<string, string> = {
  todo: "#64748b",
  in_progress: "#3b82f6",
  in_review: "#f59e0b",
  blocked: "#f97316",
  completed: "#10b981",
  cancelled: "#a1a1aa",
};
const PRIORITY_COLORS: Record<string, string> = {
  low: "#71717a",
  medium: "#38bdf8",
  high: "#f59e0b",
  critical: "#ef4444",
};

/** Short weekday + day label for the 7-day series ("Mon 03"). */
function dayLabel(date: string): string {
  const parsed = new Date(`${date}T00:00:00`);
  if (Number.isNaN(parsed.getTime())) return date;
  return parsed.toLocaleDateString(undefined, { weekday: "short", day: "numeric" });
}

/** 45 min / 1h 30m style rendering for minute counts. */
function formatMinutes(total: number): string {
  if (total < 60) return `${total}m`;
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  return minutes === 0 ? `${hours}h` : `${hours}h ${minutes}m`;
}

export function DashboardPage() {
  const dashboardQuery = useQuery({
    queryKey: ["dashboard"],
    queryFn: ({ signal }) => getDashboard(signal),
  });

  if (dashboardQuery.isError) {
    return (
      <div className="space-y-4">
        <PageHeading />
        <ErrorState error={dashboardQuery.error} onRetry={() => dashboardQuery.refetch()} />
      </div>
    );
  }

  // `data` is undefined only before the first successful load — keep
  // showing the loading state (also covers the initial "idle" render).
  const data = dashboardQuery.data;
  if (!data) {
    return (
      <div className="space-y-4">
        <PageHeading />
        <LoadingState label="Loading dashboard…" />
      </div>
    );
  }
  const kpis = [
    { label: "Projects", value: data.total_projects, icon: FolderKanban },
    { label: "Tasks", value: data.total_tasks, icon: ListTodo },
    { label: "In progress", value: data.in_progress, icon: Clock },
    { label: "Completed", value: data.completed, icon: CheckCircle2 },
    { label: "Overdue", value: data.overdue, icon: AlertTriangle },
    { label: "Work logged", value: formatMinutes(data.total_work_minutes), icon: Timer },
    { label: "Work logs", value: data.total_work_logs, icon: ListTodo },
  ];

  const statusSeries = [
    { id: "todo", label: "Todo", value: data.tasks_by_status.todo },
    { id: "in_progress", label: "In progress", value: data.tasks_by_status.in_progress },
    { id: "in_review", label: "In review", value: data.tasks_by_status.in_review },
    { id: "blocked", label: "Blocked", value: data.tasks_by_status.blocked },
    { id: "completed", label: "Completed", value: data.tasks_by_status.completed },
    { id: "cancelled", label: "Cancelled", value: data.tasks_by_status.cancelled },
  ];
  const prioritySeries = [
    { id: "low", label: "Low", value: data.tasks_by_priority.low },
    { id: "medium", label: "Medium", value: data.tasks_by_priority.medium },
    { id: "high", label: "High", value: data.tasks_by_priority.high },
    { id: "critical", label: "Critical", value: data.tasks_by_priority.critical },
  ];

  return (
    <div className="space-y-4">
      <PageHeading />

      {/* KPI row: real numbers from the API + the live backend card.
          8 tiles → 4 × 2 rows on wide screens keeps the grid balanced. */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <BackendStatus />
        {kpis.map(({ label, value, icon: Icon }) => (
          <Card key={label} className="min-w-0">
            <CardHeader>
              <CardTitle className="text-sm font-medium text-muted-foreground">
                {label}
              </CardTitle>
            </CardHeader>
            <CardContent>
              <div className="flex items-center gap-3">
                <Icon className="h-5 w-5 shrink-0 text-muted-foreground" />
                <p className="truncate text-2xl font-semibold tabular-nums">{value}</p>
              </div>
            </CardContent>
          </Card>
        ))}
      </div>

      {/* Charts row: status pie + priority bars, both from the same
          response. `isAnimationActive={false}` everywhere: Recharts
          animates shapes via requestAnimationFrame (throttled in
          background tabs), and a local tool should render instantly. */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Tasks by status</CardTitle>
          </CardHeader>
          <CardContent className="h-64">
            {data.total_tasks === 0 ? (
              <ChartEmpty text="No tasks yet." />
            ) : (
              <ResponsiveContainer width="100%" height="100%">
                <PieChart>
                  <Pie
                    data={statusSeries.filter((entry) => entry.value > 0)}
                    dataKey="value"
                    nameKey="label"
                    innerRadius={50}
                    outerRadius={80}
                    paddingAngle={2}
                    isAnimationActive={false}
                  >
                    {statusSeries
                      .filter((entry) => entry.value > 0)
                      .map((entry) => (
                        <Cell key={entry.id} fill={STATUS_COLORS[entry.id]} />
                      ))}
                  </Pie>
                  <Tooltip />
                  <Legend iconType="circle" wrapperStyle={{ fontSize: 12 }} />
                </PieChart>
              </ResponsiveContainer>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Tasks by priority</CardTitle>
          </CardHeader>
          <CardContent className="h-64">
            {data.total_tasks === 0 ? (
              <ChartEmpty text="No tasks yet." />
            ) : (
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={prioritySeries}>
                  <CartesianGrid strokeDasharray="3 3" stroke="hsl(var(--border))" />
                  <XAxis dataKey="label" tickLine={false} />
                  <YAxis allowDecimals={false} tickLine={false} />
                  <Tooltip cursor={{ fill: "hsl(var(--accent))" }} />
                  <Bar dataKey="value" radius={[4, 4, 0, 0]} isAnimationActive={false}>
                    {prioritySeries.map((entry) => (
                      <Cell key={entry.id} fill={PRIORITY_COLORS[entry.id]} />
                    ))}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            )}
          </CardContent>
        </Card>
      </div>

      {/* Weekly activity (7-day series with work-log minutes, Phase 3). */}
      <Card>
        <CardHeader>
          <CardTitle>Activity — last 7 days</CardTitle>
        </CardHeader>
        <CardContent className="h-56">
          <ResponsiveContainer width="100%" height="100%">
            <AreaChart data={data.weekly_activity.days.map((day) => ({ ...day, label: dayLabel(day.date) }))}>
              <defs>
                <linearGradient id="activityFill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="#3b82f6" stopOpacity={0.4} />
                  <stop offset="95%" stopColor="#3b82f6" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke="hsl(var(--border))" />
              <XAxis dataKey="label" tickLine={false} />
              <YAxis allowDecimals={false} tickLine={false} />
              <Tooltip />
              <Area
                type="monotone"
                dataKey="minutes"
                name="Minutes"
                stroke="#3b82f6"
                fill="url(#activityFill)"
                isAnimationActive={false}
              />
            </AreaChart>
          </ResponsiveContainer>
        </CardContent>
      </Card>

      {/* Three list cards: 1.1 / 1.1 / 1 fractions on desktop, two
          columns on tablet, stacked on mobile (refinement brief §3). */}
      <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-[1.1fr_1.1fr_1fr]">
        <RecentTasksCard tasks={data.recent_tasks} />
        <RecentActivitiesCard activities={data.recent_activities} />
        <ProjectOverviewCard projects={data.project_overview} />
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------
// The three list cards, split into tiny components so each card stays
// readable and each row hierarchy is explicit.
// ---------------------------------------------------------------------------

/**
 * Recent tasks — row hierarchy (refinement brief §2A):
 *  row 1: task number + title (truncates) — progress % right-aligned
 *  row 2: category (secondary) — status + priority badges
 *  row 3: consistent full-width progress bar
 * Badges can never overlap the title because every row is its own
 * flex line with `min-w-0` + truncation on the text side.
 */
function RecentTasksCard({ tasks }: { tasks: RecentTask[] }) {
  return (
    <Card>
      <CardHeader>
        <div className="flex items-center justify-between gap-2">
          <CardTitle>Recent tasks</CardTitle>
          <Link to="/tasks" className="shrink-0 text-xs text-primary hover:underline">
            View all
          </Link>
        </div>
      </CardHeader>
      <CardContent>
        {tasks.length === 0 ? (
          <div className="py-8 text-center text-sm text-muted-foreground">
            No tasks yet —{" "}
            <Link to="/projects" className="text-primary hover:underline">
              create a project
            </Link>{" "}
            first.
          </div>
        ) : (
          <ul className="divide-y">
            {tasks.slice(0, 10).map((task) => (
              <RecentTaskRow key={task.id} task={task} />
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}

function RecentTaskRow({ task }: { task: RecentTask }) {
  // The progress percentage appears EXACTLY ONCE per row: right of the
  // bar on row 3 (fix 2026-12-03 — it was duplicated on row 1 + under
  // the bar via ProgressIndicator's built-in label). The bar styling
  // mirrors ProgressIndicator so the Tasks/TaskDetail pages stay
  // visually consistent (shared component untouched — other pages keep
  // their labeled bars).
  const clamped = Math.min(100, Math.max(0, task.progress));
  return (
    <li className="space-y-1.5 py-3 first:pt-1 last:pb-1">
      {/* Row 1 — identity: number + title (no percentage here). */}
      <div className="flex items-baseline gap-2">
        <Link
          to={`/tasks/${task.id}`}
          className="min-w-0 flex-1 truncate text-sm font-medium hover:text-primary"
          title={`${task.task_number} · ${task.title}`}
        >
          {task.task_number} · {task.title}
        </Link>
      </div>
      {/* Row 2 — context: category + status + priority. */}
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="text-xs uppercase tracking-wide text-muted-foreground">
          {task.category}
        </span>
        <StatusBadge status={task.status} />
        <PriorityBadge priority={task.priority} />
      </div>
      {/* Row 3 — progress bar takes the remaining width, percentage
          right-aligned on the same line (never truncated). */}
      <div className="flex items-center gap-2">
        <div className="h-1.5 min-w-0 flex-1 overflow-hidden rounded-full bg-muted">
          <div
            className="h-full rounded-full bg-primary transition-all"
            style={{ width: `${clamped}%` }}
          />
        </div>
        <span className="w-9 shrink-0 text-right text-xs tabular-nums text-muted-foreground">
          {task.progress}%
        </span>
      </div>
    </li>
  );
}

/**
 * Recent activities — row hierarchy (refinement brief §2B):
 *  row 1: task number + title (truncates) — duration right-aligned
 *  row 2: activity date (secondary, small)
 *  row 3: description — wraps naturally (no truncation)
 */
function RecentActivitiesCard({ activities }: { activities: RecentActivity[] }) {
  return (
    <Card>
      <CardHeader>
        <div className="flex items-center justify-between gap-2">
          <CardTitle>Recent activities</CardTitle>
        </div>
      </CardHeader>
      <CardContent>
        {activities.length === 0 ? (
          <div className="py-8 text-center text-sm text-muted-foreground">
            No work logged yet — add entries from a task's Work log section.
          </div>
        ) : (
          <ul className="divide-y">
            {activities.map((activity) => (
              <li key={activity.work_log_id} className="space-y-1 py-3 first:pt-1 last:pb-1">
                <div className="flex items-baseline gap-2">
                  <p
                    className="min-w-0 flex-1 truncate text-sm font-medium"
                    title={`${activity.task_number} · ${activity.task_title}`}
                  >
                    {activity.task_number} · {activity.task_title}
                  </p>
                  <span className="shrink-0 text-xs tabular-nums text-muted-foreground">
                    {formatMinutes(activity.duration_minutes)}
                  </span>
                </div>
                <p className="text-xs tabular-nums text-muted-foreground">
                  {activity.activity_date}
                </p>
                {activity.description && (
                  <p className="text-sm leading-5 text-foreground/80">
                    {activity.description}
                  </p>
                )}
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}

/**
 * Project overview — row hierarchy (refinement brief §2C):
 *  row 1: project name (truncates) — total duration right-aligned
 *  row 2: task statistics (visually secondary)
 */
function ProjectOverviewCard({ projects }: { projects: ProjectOverviewItem[] }) {
  return (
    <Card>
      <CardHeader>
        <div className="flex items-center justify-between gap-2">
          <CardTitle>Project overview</CardTitle>
        </div>
      </CardHeader>
      <CardContent>
        {projects.length === 0 ? (
          <div className="py-8 text-center text-sm text-muted-foreground">
            No projects yet.
          </div>
        ) : (
          <ul className="divide-y">
            {projects.slice(0, 8).map((project) => (
              <li key={project.project_id} className="space-y-1 py-3 first:pt-1 last:pb-1">
                <div className="flex items-baseline gap-2">
                  <Link
                    to="/projects"
                    className="min-w-0 flex-1 truncate text-sm font-medium hover:text-primary"
                    title={project.name}
                  >
                    {project.name}
                  </Link>
                  <span className="shrink-0 text-xs tabular-nums text-muted-foreground">
                    {formatMinutes(project.total_minutes)}
                  </span>
                </div>
                <p className="text-xs text-muted-foreground">
                  {project.task_total} task{project.task_total === 1 ? "" : "s"} ·{" "}
                  {project.in_progress} in progress · {project.completed} done
                </p>
              </li>
            ))}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}

function PageHeading() {
  return (
    <div>
      <h2 className="text-lg font-semibold">Dashboard</h2>
      <p className="text-sm text-muted-foreground">
        Live numbers from your local database — refreshes automatically when
        projects or tasks change.
      </p>
    </div>
  );
}

function ChartEmpty({ text }: { text: string }) {
  return (
    <div className="flex h-full items-center justify-center">
      <p className="text-sm text-muted-foreground">{text}</p>
    </div>
  );
}
