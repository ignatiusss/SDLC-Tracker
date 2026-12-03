/**
 * TypeScript types that mirror the backend JSON.
 *
 * One place for every DTO, imported everywhere, so a backend change is
 * caught by the compiler. Field names match the Rust structs in
 * backend/src/models.rs exactly (serde keeps them as-is: snake_case).
 */

/** `GET /api/health` (Phase 1 brief STEP 2). */
export interface HealthResponse {
  success: boolean;
  message: string;
}

/** Upload/attachment limits from SRS FR-007 (A-07 / OQ-001 defaults). */
export interface AppLimits {
  max_upload_mb: number;
  max_attachments_per_task: number;
}

/** `GET /api/config` — API-001 in docs/API_SPECIFICATION.md. */
export interface ConfigResponse {
  app_version: string;
  bind: string;
  data_dir: string;
  db_path: string;
  attachment_dir: string;
  limits: AppLimits;
}

/**
 * Standard error envelope (docs/SYSTEM_ARCHITECTURE.md §4).
 * Every non-2xx response carries this shape; the client maps `code` to
 * user-facing messages.
 */
export interface ApiErrorResponse {
  error: {
    code: string;
    message: string;
    details: Array<{ field: string; reason: string }>;
  };
}

// ---------------------------------------------------------------------------
// Phase 2 — Projects / Tasks / Dashboard / Settings
// ---------------------------------------------------------------------------

/** Project statuses (SRS FR-002). */
export const PROJECT_STATUSES = [
  "ACTIVE",
  "ON_HOLD",
  "ARCHIVED",
  "COMPLETED",
] as const;
export type ProjectStatus = (typeof PROJECT_STATUSES)[number];

/** Task statuses (SRS FR-003 lifecycle). */
export const TASK_STATUSES = [
  "TODO",
  "IN_PROGRESS",
  "IN_REVIEW",
  "BLOCKED",
  "COMPLETED",
  "CANCELLED",
] as const;
export type TaskStatus = (typeof TASK_STATUSES)[number];

/** Task categories (SRS FR-003). */
export const TASK_CATEGORIES = [
  "FEATURE",
  "BUG_FIX",
  "ENHANCEMENT",
  "MAINTENANCE",
  "RESEARCH",
  "DOCUMENTATION",
] as const;
export type TaskCategory = (typeof TASK_CATEGORIES)[number];

/** Priorities (SRS FR-003). */
export const PRIORITIES = ["LOW", "MEDIUM", "HIGH", "CRITICAL"] as const;
export type Priority = (typeof PRIORITIES)[number];

/** One row of the `projects` table (DB-001). */
export interface Project {
  id: number;
  name: string;
  description: string;
  repository_url: string;
  status: ProjectStatus;
  created_at: string;
  updated_at: string;
}

/** Request body for `POST`/`PUT /api/projects` (API-004/006). */
export interface ProjectInput {
  name: string;
  description?: string;
  repository_url?: string;
  /** Defaults to ACTIVE on the backend. */
  status?: ProjectStatus;
}

/** One task as the API sees it (DB-002 + work-log sum). */
export interface Task {
  id: number;
  task_number: string;
  project_id: number;
  title: string;
  doc_url: string;
  git_branch: string;
  description: string;
  category: TaskCategory;
  priority: Priority;
  assigned_person: string;
  assigned_date: string | null;
  start_date: string | null;
  target_end_date: string | null;
  actual_end_date: string | null;
  status: TaskStatus;
  progress: number;
  commit_hash: string | null;
  result_summary: string;
  notes_blockers: string;
  created_at: string;
  updated_at: string;
  /** All-time work-log minutes (0 until Phase 3 adds work logs). */
  total_minutes: number;
}

/** Request body for `POST /api/tasks` (API-009). */
export interface TaskCreateInput {
  /** Blank/omitted → auto `T-NNNN` (A-04). */
  task_number?: string;
  project_id: number;
  title: string;
  doc_url?: string;
  git_branch?: string;
  description?: string;
  category?: TaskCategory;
  priority?: Priority;
  assigned_person?: string;
  assigned_date?: string;
  start_date?: string;
  target_end_date?: string;
  actual_end_date?: string;
  /** A new task starts as TODO; the backend rejects anything else. */
  status?: TaskStatus;
  progress?: number;
  /** Strict hex 1–64 after trim; blank → NULL (OQ-017). */
  commit_hash?: string;
  result_summary?: string;
  notes_blockers?: string;
}

/** Request body for `PUT /api/tasks/:id` (API-011): every mutable field. */
export interface TaskUpdateInput {
  project_id?: number;
  title: string;
  doc_url?: string;
  git_branch?: string;
  description?: string;
  category?: TaskCategory;
  priority?: Priority;
  assigned_person?: string;
  assigned_date?: string;
  start_date?: string;
  target_end_date?: string;
  actual_end_date?: string;
  /** Required on update: same value = no-op, different = transition check. */
  status: TaskStatus;
  progress?: number;
  commit_hash?: string;
  result_summary?: string;
  notes_blockers?: string;
}

/** Query params for `GET /api/tasks` (API-008). */
export interface TaskQueryParams {
  project_id?: number;
  status?: TaskStatus;
  priority?: Priority;
  category?: TaskCategory;
  /** Case-insensitive match on title / task_number / description. */
  search?: string;
  target_from?: string;
  target_to?: string;
  /** Whitelisted on the backend: title, priority, status, updated_at. */
  sort?: "title" | "priority" | "status" | "updated_at";
  order?: "asc" | "desc";
  page?: number;
  per_page?: number;
}

/** Query params for `GET /api/projects` (API-003). */
export interface ProjectQueryParams {
  search?: string;
  status?: ProjectStatus;
  sort?: "name" | "status" | "updated_at";
  order?: "asc" | "desc";
  page?: number;
  per_page?: number;
}

/** Standard paginated list response (docs/API_SPECIFICATION.md §1). */
export interface Paged<T> {
  items: T[];
  page: number;
  per_page: number;
  total: number;
}

/** `GET /api/dashboard` (SRS FR-001 calculation rules). */
export interface DashboardResponse {
  total_projects: number;
  total_tasks: number;
  tasks_by_status: {
    todo: number;
    in_progress: number;
    in_review: number;
    blocked: number;
    completed: number;
    cancelled: number;
  };
  tasks_by_priority: {
    low: number;
    medium: number;
    high: number;
    critical: number;
  };
  in_progress: number;
  completed: number;
  /** target_end_date < today AND not COMPLETED/CANCELLED (A-01). */
  overdue: number;
  /** 7-day series ending today (0-minute days included). */
  weekly_activity: {
    total_minutes: number;
    days: Array<{ date: string; minutes: number; log_count: number }>;
  };
  total_work_minutes: number;
  /** All-time work-log count (Phase 3). */
  total_work_logs: number;
  recent_activities: Array<{
    work_log_id: number;
    activity_date: string;
    description: string;
    duration_minutes: number;
    task_title: string;
    task_number: string;
    project_name: string;
  }>;
  /** Latest 10 tasks by updated_at (Phase 2 brief §7). */
  recent_tasks: Task[];
  project_overview: Array<{
    project_id: number;
    name: string;
    task_total: number;
    in_progress: number;
    completed: number;
    total_minutes: number;
  }>;
}

/** One row of `recent_activities` (Phase 3, SRS FR-006 dashboard summary). */
export type RecentActivity = DashboardResponse["recent_activities"][number];
/** One row of `project_overview` (SRS FR-001). */
export type ProjectOverviewItem = DashboardResponse["project_overview"][number];
/** The dashboard's `recent_tasks` are plain task rows. */
export type RecentTask = DashboardResponse["recent_tasks"][number];

/** Theme values the settings API accepts (SRS FR-011). */
export type Theme = "dark" | "light";

/** `GET /api/settings` (API-025): defaults merged with stored values. */
export interface SettingsResponse {
  theme: Theme;
  default_report_format: string;
}

/** `PUT /api/settings` (API-026): any subset, closed key set. */
export interface SettingsInput {
  theme?: Theme;
  default_report_format?: string;
}

// ---------------------------------------------------------------------------
// Phase 3 — Work Logs + Attachments
// ---------------------------------------------------------------------------

/** One row of the `work_logs` table (DB-003). */
export interface WorkLog {
  id: number;
  task_id: number;
  /** `YYYY-MM-DD` calendar date (future dates allowed — planning). */
  activity_date: string;
  description: string;
  /** 1–1440 minutes per log. */
  duration_minutes: number;
  created_at: string;
  updated_at: string;
}

/** Body for `POST /api/tasks/:id/logs` (API-014). */
export interface WorkLogCreateInput {
  activity_date: string;
  description?: string;
  duration_minutes: number;
}

/** Body for `PUT /api/logs/:id` (API-015). `task_id` is not updatable. */
export interface WorkLogUpdateInput {
  activity_date: string;
  description?: string;
  duration_minutes: number;
}

/** One row of the `attachments` table (DB-004). */
/**
 * The shared report dataset (SRS FR-010 / API-022…024). The JSON preview
 * endpoint (`GET /api/reports/summary`) returns exactly this shape; the
 * file exports render the same data in Markdown/XLSX/PDF.
 */
export interface ReportLog {
  activity_date: string;
  description: string;
  duration_minutes: number;
  task_number: string;
}

export interface ReportTask {
  task_number: string;
  title: string;
  category: string;
  priority: string;
  status: string;
  progress: number;
  git_branch: string;
  commit_hash: string;
  doc_url: string;
  target_end_date: string;
  result_summary: string;
  notes_blockers: string;
  total_minutes: number;
  logs: ReportLog[];
}

export interface ReportProject {
  name: string;
  description: string;
  tasks: ReportTask[];
  minutes: number;
}

export interface ReportData {
  from: string;
  to: string;
  used_defaults: boolean;
  generated_at: string;
  total_tasks: number;
  total_minutes: number;
  total_logs: number;
  projects: ReportProject[];
}

export interface Attachment {
  id: number;
  task_id: number;
  filename_original: string;
  /** UUID-relative path under the storage dir — never an absolute path. */
  storage_key: string;
  size_bytes: number;
  content_type: string;
  uploaded_at: string;
}
