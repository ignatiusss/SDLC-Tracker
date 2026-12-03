//! Data structures that cross the HTTP boundary (JSON) or sit in app state.
//!
//! Keep these plain: one struct per thing, `#[derive(Serialize)]` so Axum can
//! turn them into JSON responses.

/// Shared application configuration. Built once at startup in `main.rs`,
/// cloned into the Axum state so every request can see it.
///
/// Cloning is cheap here: every field is a `String`/`u32`, and `AppState`
/// itself is a `Clone` of just these values.
#[derive(Clone)]
pub struct AppConfig {
    pub app_version: String,
    /// Human-readable bind address, e.g. "127.0.0.1:3000".
    pub bind: String,
    pub data_dir: String,
    pub db_path: String,
    pub attachment_dir: String,
    pub limits: AppLimits,
}

/// Upload/attachment limits from docs/SRS.md FR-007 (assumption A-07, OQ-001
/// proceed-with defaults).
#[derive(Clone, serde::Serialize)]
pub struct AppLimits {
    pub max_upload_mb: u32,
    pub max_attachments_per_task: u32,
}

/// Response body of `GET /api/health` (approved in the Phase 1 brief; this
/// endpoint is a Phase 1 addition on top of the frozen API spec).
#[derive(serde::Serialize)]
pub struct HealthResponse {
    pub success: bool,
    pub message: String,
}

/// Response body of `GET /api/config` (API-001 in docs/API_SPECIFICATION.md,
/// without the removed Git fields).
#[derive(serde::Serialize)]
pub struct ConfigResponse {
    pub app_version: String,
    pub bind: String,
    pub data_dir: String,
    pub db_path: String,
    pub attachment_dir: String,
    pub limits: AppLimits,
}

impl From<&AppConfig> for ConfigResponse {
    fn from(config: &AppConfig) -> Self {
        Self {
            app_version: config.app_version.clone(),
            bind: config.bind.clone(),
            data_dir: config.data_dir.clone(),
            db_path: config.db_path.clone(),
            attachment_dir: config.attachment_dir.clone(),
            limits: config.limits.clone(),
        }
    }
}

/// Everything one handler may need per request: the live database pool plus
/// the static config. Axum passes it to handlers via `.with_state(...)` in
/// `routes.rs` and reads it with the `State(app)` extractor.
#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub config: AppConfig,
}

// ---------------------------------------------------------------------------
// Phase 2 — Projects / Tasks / Dashboard / Settings
// ---------------------------------------------------------------------------

/// One row of the `projects` table (DB-001 in docs/DATABASE_DESIGN.md).
/// `FromRow` lets SQLx turn a database row into this struct directly —
/// field names must match column names exactly.
#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub description: String,
    pub repository_url: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

/// Request body for `POST /api/projects` and `PUT /api/projects/:id`
/// (API-004/006). `serde(default)` makes the optional fields optional in
/// JSON too, with a sensible fallback.
#[derive(serde::Deserialize, Default)]
pub struct ProjectInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub repository_url: String,
    /// Defaults to ACTIVE; validated against PROJECT_STATUSES.
    #[serde(default = "default_project_status")]
    pub status: String,
}

fn default_project_status() -> String {
    "ACTIVE".to_string()
}

/// One task as the API sees it (DB-002 + the all-time work-log sum).
/// `Option<String>` mirrors the nullable date/commit columns: the API sends
/// JSON `null` when a date is unset.
#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Task {
    pub id: i64,
    pub task_number: String,
    pub project_id: i64,
    pub title: String,
    pub doc_url: String,
    pub git_branch: String,
    pub description: String,
    pub category: String,
    pub priority: String,
    pub assigned_person: String,
    pub assigned_date: Option<String>,
    pub start_date: Option<String>,
    pub target_end_date: Option<String>,
    pub actual_end_date: Option<String>,
    pub status: String,
    pub progress: i32,
    pub commit_hash: Option<String>,
    pub result_summary: String,
    pub notes_blockers: String,
    pub created_at: String,
    pub updated_at: String,
    /// SUM of this task's work-log durations (0 in Phase 2 — no logs yet,
    /// but the field exists now so the API shape never changes in Phase 3).
    pub total_minutes: i64,
}

/// Request body for `POST /api/tasks` (API-009). `task_number` blank →
/// auto `T-NNNN` (A-04). `commit_hash` blank/omitted → NULL.
#[derive(serde::Deserialize)]
pub struct TaskCreate {
    #[serde(default)]
    pub task_number: Option<String>,
    pub project_id: i64,
    pub title: String,
    #[serde(default)]
    pub doc_url: Option<String>,
    #[serde(default)]
    pub git_branch: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Defaults: FEATURE / MEDIUM / TODO / 0 (SRS FR-003).
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default)]
    pub assigned_person: Option<String>,
    #[serde(default)]
    pub assigned_date: Option<String>,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub target_end_date: Option<String>,
    #[serde(default)]
    pub actual_end_date: Option<String>,
    /// A new task starts as TODO; any other value is a 422.
    #[serde(default = "default_task_status")]
    pub status: String,
    #[serde(default)]
    pub progress: i32,
    #[serde(default)]
    pub commit_hash: Option<String>,
    #[serde(default)]
    pub result_summary: Option<String>,
    #[serde(default)]
    pub notes_blockers: Option<String>,
}

fn default_category() -> String {
    "FEATURE".to_string()
}
fn default_priority() -> String {
    "MEDIUM".to_string()
}
fn default_task_status() -> String {
    "TODO".to_string()
}

/// Request body for `PUT /api/tasks/:id` (API-011): every mutable field.
/// `task_number`/`created_at`/`updated_at` are not accepted (immutable or
/// server-managed).
#[derive(serde::Deserialize)]
pub struct TaskUpdate {
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub doc_url: Option<String>,
    #[serde(default)]
    pub git_branch: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    #[serde(default)]
    pub assigned_person: Option<String>,
    #[serde(default)]
    pub assigned_date: Option<String>,
    #[serde(default)]
    pub start_date: Option<String>,
    #[serde(default)]
    pub target_end_date: Option<String>,
    #[serde(default)]
    pub actual_end_date: Option<String>,
    /// A missing/empty status means "no change" (kept = no-op). The
    /// transition check (FR-003) only runs on a real change, so a
    /// partial update like `{"status": "COMPLETED"}` keeps every other
    /// field as stored.
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub progress: i32,
    #[serde(default)]
    pub commit_hash: Option<String>,
    #[serde(default)]
    pub result_summary: Option<String>,
    #[serde(default)]
    pub notes_blockers: Option<String>,
}

/// Query-string params for `GET /api/tasks` (API-008). Axum fills this
/// from the URL query; `Option` fields stay `None` when absent.
#[derive(serde::Deserialize)]
pub struct TaskQuery {
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub priority: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    /// Case-insensitive match on title / task_number / description.
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub target_from: Option<String>,
    #[serde(default)]
    pub target_to: Option<String>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

/// Query-string params for `GET /api/projects` (API-003).
#[derive(serde::Deserialize)]
pub struct ProjectQuery {
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

/// Standard paginated list response (docs/API_SPECIFICATION.md §1):
/// `{ items, page, per_page, total }`.
#[derive(serde::Serialize)]
pub struct Paged<T> {
    pub items: Vec<T>,
    pub page: i64,
    pub per_page: i64,
    pub total: i64,
}

/// `GET /api/dashboard` response (SRS FR-001 calculation rules).
#[derive(serde::Serialize)]
pub struct DashboardResponse {
    pub total_projects: i64,
    pub total_tasks: i64,
    pub tasks_by_status: StatusCounts,
    pub tasks_by_priority: PriorityCounts,
    pub in_progress: i64,
    pub completed: i64,
    /// target_end_date < today AND status not in {COMPLETED, CANCELLED}
    /// (A-01).
    pub overdue: i64,
    /// 7-day series ending today (0-minute days included, SRS FR-001).
    pub weekly_activity: WeeklyActivity,
    /// All-time work-log minutes (0 until work logs exist).
    pub total_work_minutes: i64,
    /// All-time work-log count (Phase 3 brief §7: "work log count").
    /// New field added in Phase 3 — additive, no existing client breaks.
    pub total_work_logs: i64,
    /// Latest 10 work logs (empty until Phase 3) — SRS FR-001.
    pub recent_activities: Vec<RecentActivity>,
    /// Latest 10 tasks by `updated_at` (Phase 2 brief §7).
    pub recent_tasks: Vec<Task>,
    /// Per-project task counts + logged minutes (SRS FR-001).
    pub project_overview: Vec<ProjectOverview>,
}

#[derive(serde::Serialize)]
pub struct StatusCounts {
    pub todo: i64,
    pub in_progress: i64,
    pub in_review: i64,
    pub blocked: i64,
    pub completed: i64,
    pub cancelled: i64,
}

#[derive(serde::Serialize)]
pub struct PriorityCounts {
    pub low: i64,
    pub medium: i64,
    pub high: i64,
    pub critical: i64,
}

#[derive(serde::Serialize)]
pub struct WeeklyActivity {
    pub total_minutes: i64,
    pub days: Vec<ActivityDay>,
}

#[derive(serde::Serialize)]
pub struct ActivityDay {
    pub date: String,
    pub minutes: i64,
    pub log_count: i64,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct RecentActivity {
    pub work_log_id: i64,
    pub activity_date: String,
    pub description: String,
    pub duration_minutes: i64,
    pub task_title: String,
    pub task_number: String,
    pub project_name: String,
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct ProjectOverview {
    pub project_id: i64,
    pub name: String,
    pub task_total: i64,
    pub in_progress: i64,
    pub completed: i64,
    pub total_minutes: i64,
}

/// `GET /api/settings` response (API-025): defaults merged with stored
/// values.
#[derive(serde::Serialize)]
pub struct SettingsResponse {
    pub theme: String,
    pub default_report_format: String,
}

/// `PUT /api/settings` body (API-026): any subset, closed key set,
/// unknown keys → 422 (`deny_unknown_fields`).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsInput {
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub default_report_format: Option<String>,
}

// ---------------------------------------------------------------------------
// Phase 3 — Work Logs (API-013…016)
// ---------------------------------------------------------------------------

/// One row of the `work_logs` table (DB-003 in docs/DATABASE_DESIGN.md).
#[derive(sqlx::FromRow, serde::Serialize)]
pub struct WorkLog {
    pub id: i64,
    pub task_id: i64,
    /// `YYYY-MM-DD` calendar date (SRS glossary; future dates allowed — A-05 planning).
    pub activity_date: String,
    pub description: String,
    /// 1–1440 minutes per log (SRS FR-005).
    pub duration_minutes: i64,
    pub created_at: String,
    pub updated_at: String,
}

/// Query-string params for `GET /api/tasks/:id/logs` (API-013).
#[derive(serde::Deserialize)]
pub struct WorkLogQuery {
    /// Inclusive period filter on `activity_date` (SRS FR-006).
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    /// `activity_date` (default) or `created_at`.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub per_page: Option<i64>,
}

/// Body for `POST /api/tasks/:id/logs` (API-014). `task_id` comes from
/// the URL — the body never carries it.
#[derive(serde::Deserialize)]
pub struct WorkLogCreate {
    pub activity_date: String,
    #[serde(default)]
    pub description: String,
    pub duration_minutes: i64,
}

/// Body for `PUT /api/logs/:id` (API-015). `task_id` is NOT updatable —
/// if the client sends it, the request is a 422 (SRS FR-005: a log
/// belongs to one task for its whole life).
#[derive(serde::Deserialize)]
pub struct WorkLogUpdate {
    pub activity_date: String,
    #[serde(default)]
    pub description: String,
    pub duration_minutes: i64,
    #[serde(default)]
    pub task_id: Option<i64>,
}

// ---------------------------------------------------------------------------
// Phase 3 — Attachments (API-017…020)
// ---------------------------------------------------------------------------

/// One row of the `attachments` table (DB-004 in docs/DATABASE_DESIGN.md).
/// `storage_key` is the UUID-relative path under the attachments
/// directory (`<task_id>/<uuid4><ext>`); absolute paths never leave the
/// backend.
#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Attachment {
    pub id: i64,
    pub task_id: i64,
    pub filename_original: String,
    pub storage_key: String,
    pub size_bytes: i64,
    pub content_type: String,
    pub uploaded_at: String,
}
