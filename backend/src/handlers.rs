//! HTTP handlers: the functions Axum calls when a request arrives.
//!
//! A handler in Axum is just an `async fn` that takes "extractors" as
//! arguments (State, Query, Path, Json, ...) and returns either a value
//! (Axum serializes it to JSON) or `Result<_, AppError>` (Axum maps the
//! error to the JSON error envelope, see `errors.rs`).
//!
//! Phase 2 handlers follow the same shape every time:
//!   1. extract input (Query/Path/Json)
//!   2. validate (`validate.rs`) → 422
//!   3. touch the database (SQLx) → 404 / 409 / 500
//!   4. return the row (200/201) or `()` (204)

use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use sqlx::QueryBuilder;
use sqlx::Sqlite;

use crate::errors::{AppError, FieldError};
use crate::models::*;
use crate::validate;

// ---------------------------------------------------------------------------
// Phase 1
// ---------------------------------------------------------------------------

/// `GET /api/health` — the simplest possible endpoint.
///
/// It returns a fixed JSON body. The frontend calls it to check whether the
/// backend is up (dashboard connection indicator, Phase 1 STEP 4).
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        success: true,
        message: "Personal SDLC Tracker API is running".to_string(),
    })
}

/// `GET /api/config` (API-001 in docs/API_SPECIFICATION.md).
///
/// `State(app)` asks Axum for the `AppState` value that was attached to the
/// router in `routes.rs`. Note it is a *reference*: the handler only reads
/// the config, so we do not need to clone the pool into the request.
pub async fn config(State(app): State<AppState>) -> Json<ConfigResponse> {
    tracing::debug!("serving /api/config");
    Json(ConfigResponse::from(&app.config))
}

// ---------------------------------------------------------------------------
// Projects (API-003…007)
// ---------------------------------------------------------------------------

/// Push the optional project filters onto a QueryBuilder. Used by BOTH the
/// COUNT query and the page query so they always agree (parameterized —
/// user input is bound, never concatenated, Phase 2 brief §9).
///
/// Note the LIKE details: `projects.name` carries `COLLATE NOCASE`
/// (0001_init.sql), so `name LIKE` is case-insensitive by itself;
/// `description` needs `LOWER()` on both sides to be case-insensitive.
fn push_project_filters(qb: &mut QueryBuilder<Sqlite>, q: &ProjectQuery) {
    if let Some(search) = q.search.as_ref().filter(|s| !s.trim().is_empty()) {
        let pattern = format!("%{}%", search.trim());
        let lower_pattern = pattern.to_lowercase();
        qb.push(" AND (name LIKE ")
            .push_bind(pattern)
            .push(" OR LOWER(description) LIKE ")
            .push_bind(lower_pattern)
            .push(")");
    }
    if let Some(status) = &q.status {
        qb.push(" AND status = ").push_bind(status.clone());
    }
}

/// `GET /api/projects` — list with search / status filter / pagination.
pub async fn list_projects(
    State(app): State<AppState>,
    Query(q): Query<ProjectQuery>,
) -> Result<Json<Paged<Project>>, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(50).clamp(1, 200);

    // Which column may we sort by? Whitelist — anything else falls back
    // to updated_at (never let a URL pick the sort column directly).
    let sort_column = match q.sort.as_deref() {
        Some("name") => "name",
        Some("created_at") => "created_at",
        _ => "updated_at",
    };
    let order = if q.order.as_deref() == Some("asc") {
        "ASC"
    } else {
        "DESC"
    };

    // COUNT query (for the pagination envelope's `total`): same filters,
    // different SELECT. `WHERE 1=1` makes the filter pushes read naturally
    // ("... WHERE 1=1 AND status = ?"); it is a no-op predicate.
    let mut count_query = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM projects WHERE 1=1");
    push_project_filters(&mut count_query, &q);
    let total_row: (i64,) = count_query.build_query_as().fetch_one(&app.db).await?;
    let total = total_row.0;

    // Page of rows. The ORDER BY column/direction are inlined (both come
    // from the whitelist above, so no user input reaches the SQL text);
    // LIMIT/OFFSET stay bound values.
    let mut items_query = QueryBuilder::<Sqlite>::new(
        "SELECT id, name, description, repository_url, status, created_at, updated_at FROM projects WHERE 1=1",
    );
    push_project_filters(&mut items_query, &q);
    items_query.push(format!(" ORDER BY {sort_column} {order} LIMIT "));
    items_query
        .push_bind(per_page)
        .push(" OFFSET ")
        .push_bind((page - 1) * per_page);
    let items: Vec<Project> = items_query.build_query_as().fetch_all(&app.db).await?;

    Ok(Json(Paged {
        items,
        page,
        per_page,
        total,
    }))
}

/// `GET /api/projects/:id` — one project or 404.
///
/// `Path(id)` gives the `:id` segment parsed as `i64` (Axum returns 400
/// automatically if it's not a number).
pub async fn get_project(
    State(app): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Project>, AppError> {
    let project: Option<Project> = sqlx::query_as("SELECT * FROM projects WHERE id = ?")
        .bind(id)
        .fetch_optional(&app.db)
        .await?;
    project.map(Json).ok_or(AppError::NotFound("project"))
}

/// Shared validation for project create/update.
fn project_values(input: &ProjectInput) -> Result<(), AppError> {
    let errors = validate::validate_project(
        &input.name,
        &input.description,
        &input.repository_url,
        &input.status,
    );
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    Ok(())
}

/// `POST /api/projects` (API-004) → 201.
///
/// The duplicate-name case surfaces as a SQLite UNIQUE violation, which we
/// translate into the documented 409 `CONFLICT`.
pub async fn create_project(
    State(app): State<AppState>,
    Json(input): Json<ProjectInput>,
) -> Result<(StatusCode, Json<Project>), AppError> {
    project_values(&input)?;

    let name = input.name.trim().to_string();
    let result = sqlx::query(
        "INSERT INTO projects (name, description, repository_url, status)
         VALUES (?, ?, ?, ?)",
    )
    .bind(name.clone())
    .bind(input.description.trim().to_string())
    .bind(input.repository_url.trim().to_string())
    .bind(input.status.clone())
    .execute(&app.db)
    .await;

    match result {
        Err(sqlx::Error::Database(db_err)) if db_err.message().contains("UNIQUE") => {
            return Err(AppError::Conflict {
                code: "CONFLICT",
                message: format!("a project named '{name}' already exists"),
            });
        }
        other => {
            other?; // real DB failure → 500
        }
    }

    // Return the row we just inserted (fresh timestamps included).
    let project: Project = sqlx::query_as("SELECT * FROM projects WHERE name = ? COLLATE NOCASE")
        .bind(name)
        .fetch_one(&app.db)
        .await
        .map_err(|_| AppError::Internal("project vanished after insert".into()))?;
    Ok((StatusCode::CREATED, Json(project)))
}

/// `PUT /api/projects/:id` (API-006) → 200.
pub async fn update_project(
    State(app): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<ProjectInput>,
) -> Result<Json<Project>, AppError> {
    project_values(&input)?;

    let result = sqlx::query(
        "UPDATE projects
         SET name = ?, description = ?, repository_url = ?, status = ?,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?",
    )
    .bind(input.name.trim())
    .bind(input.description.trim())
    .bind(input.repository_url.trim())
    .bind(input.status.clone())
    .bind(id)
    .execute(&app.db)
    .await;

    match result {
        Ok(row) if row.rows_affected() == 0 => return Err(AppError::NotFound("project")),
        Err(sqlx::Error::Database(db_err)) if db_err.message().contains("UNIQUE") => {
            return Err(AppError::Conflict {
                code: "CONFLICT",
                message: format!("a project named '{}' already exists", input.name.trim()),
            })
        }
        Err(error) => return Err(error.into()), // real DB failure → 500
        Ok(_) => {}
    }

    // Return the fresh row (call the handler's internals directly —
    // `State`/`Path` are just tuple structs, so we can build them here).
    get_project(State(app), Path(id)).await
}

/// `DELETE /api/projects/:id` (API-007) → 204, or 409 while tasks exist
/// (SRS A-03: no implicit cascade).
pub async fn delete_project(
    State(app): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    // The FK is RESTRICT, so the delete would fail anyway — but counting
    // first gives the friendly 409 the API spec promises instead of a 500.
    let task_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE project_id = ?")
        .bind(id)
        .fetch_one(&app.db)
        .await?;
    if task_count > 0 {
        return Err(AppError::Conflict {
            code: "PROJECT_HAS_TASKS",
            message: format!("this project still has {task_count} task(s)"),
        });
    }

    let deleted = sqlx::query("DELETE FROM projects WHERE id = ?")
        .bind(id)
        .execute(&app.db)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound("project"));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Tasks (API-008…012)
// ---------------------------------------------------------------------------

/// The task-lifecycle transition table from SRS FR-003 (as a function —
/// one place, easy to read, no macros).
fn allowed_next_statuses(current: &str) -> &'static [&'static str] {
    match current {
        "TODO" => &["IN_PROGRESS", "BLOCKED", "CANCELLED"],
        "IN_PROGRESS" => &["IN_REVIEW", "BLOCKED", "COMPLETED", "CANCELLED"],
        "IN_REVIEW" => &["IN_PROGRESS", "BLOCKED", "COMPLETED", "CANCELLED"],
        "BLOCKED" => &["IN_PROGRESS", "CANCELLED"],
        // Terminal states: no transitions at all.
        "COMPLETED" | "CANCELLED" => &[],
        _ => &[],
    }
}

/// Push the optional task filters onto a QueryBuilder (COUNT + page share
/// it). Everything is `push_bind` — parameterized, never concatenated.
fn push_task_filters(qb: &mut QueryBuilder<Sqlite>, q: &TaskQuery) {
    if let Some(pid) = q.project_id {
        qb.push(" AND project_id = ").push_bind(pid);
    }
    if let Some(status) = &q.status {
        qb.push(" AND status = ").push_bind(status.clone());
    }
    if let Some(priority) = &q.priority {
        qb.push(" AND priority = ").push_bind(priority.clone());
    }
    if let Some(category) = &q.category {
        qb.push(" AND category = ").push_bind(category.clone());
    }
    if let Some(search) = q.search.as_ref().filter(|s| !s.trim().is_empty()) {
        let pattern = format!("%{}%", search.trim().to_lowercase());
        qb.push(" AND (LOWER(title) LIKE ")
            .push_bind(pattern.clone())
            .push(" OR LOWER(task_number) LIKE ")
            .push_bind(pattern.clone())
            .push(" OR LOWER(description) LIKE ")
            .push_bind(pattern)
            .push(")");
    }
    if let Some(target_from) = &q.target_from {
        qb.push(" AND target_end_date >= ")
            .push_bind(target_from.clone());
    }
    if let Some(target_to) = &q.target_to {
        qb.push(" AND target_end_date <= ")
            .push_bind(target_to.clone());
    }
}

/// `GET /api/tasks` — list with filters, sorting, and pagination
/// (API-008).
pub async fn list_tasks(
    State(app): State<AppState>,
    Query(q): Query<TaskQuery>,
) -> Result<Json<Paged<Task>>, AppError> {
    let page = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(50).clamp(1, 200);

    // Sort column whitelist (never trust the URL to pick a column).
    let sort_column = match q.sort.as_deref() {
        Some("updated_at") => "updated_at",
        Some("target_end_date") => "target_end_date",
        Some("title") => "title",
        Some("progress") => "progress",
        _ => "created_at", // default
    };
    let order = if q.order.as_deref() == Some("asc") {
        "ASC"
    } else {
        "DESC"
    };

    // COUNT for the pagination envelope (`WHERE 1=1` = no-op predicate so
    // the filter pushes read naturally).
    let mut count_query = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM tasks WHERE 1=1");
    push_task_filters(&mut count_query, &q);
    let total_row: (i64,) = count_query.build_query_as().fetch_one(&app.db).await?;
    let total = total_row.0;

    // The page of rows, with the all-time work-log sum per task. ORDER BY
    // column/direction are inlined from the whitelist (never user input);
    // LIMIT/OFFSET stay bound values.
    let mut items_query = QueryBuilder::<Sqlite>::new(
        "SELECT t.*, COALESCE((SELECT SUM(dl.duration_minutes) FROM work_logs dl
              WHERE dl.task_id = t.id), 0) AS total_minutes
         FROM tasks t WHERE 1=1",
    );
    push_task_filters(&mut items_query, &q);
    items_query.push(format!(" ORDER BY {sort_column} {order} LIMIT "));
    items_query
        .push_bind(per_page)
        .push(" OFFSET ")
        .push_bind((page - 1) * per_page);
    let items: Vec<Task> = items_query.build_query_as().fetch_all(&app.db).await?;

    Ok(Json(Paged {
        items,
        page,
        per_page,
        total,
    }))
}

/// `GET /api/tasks/:id` → 200 or 404.
pub async fn get_task(
    State(app): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Json<Task>, AppError> {
    let task: Option<Task> = QueryBuilder::<Sqlite>::new(
        "SELECT t.*, COALESCE((SELECT SUM(dl.duration_minutes) FROM work_logs dl
              WHERE dl.task_id = t.id), 0) AS total_minutes
         FROM tasks t WHERE t.id = ",
    )
    .push_bind(id)
    .build_query_as()
    .fetch_optional(&app.db)
    .await?;
    task.map(Json).ok_or(AppError::NotFound("task"))
}

/// The task fields that share validation rules between create and update.
/// Grouping them into one struct keeps `task_field_errors` to a single
/// argument instead of twelve (clippy: `too_many_arguments`).
#[derive(Debug, Default)]
struct TaskFields {
    title: String,
    doc_url: Option<String>,
    git_branch: Option<String>,
    description: Option<String>,
    category: String,
    priority: String,
    assigned_person: Option<String>,
    /// The four date fields, SRS order: assigned, start, target, actual.
    dates: [Option<String>; 4],
    progress: i32,
    commit_hash: Option<String>,
    result_summary: Option<String>,
    notes_blockers: Option<String>,
}

/// Validate the shared task text fields for create AND update; collect ALL
/// field problems at once (API spec: 422 details[] lists every violated
/// field, no fail-fast). Returns the normalized values to store:
/// (trimmed title, trimmed branch, normalized commit hash).
fn task_field_errors(
    fields: &mut TaskFields,
) -> Result<(String, String, Option<String>), AppError> {
    let mut errors: Vec<FieldError> = Vec::new();

    let title = fields.title.trim().to_string();
    if title.is_empty() || title.len() > 200 {
        errors.push(FieldError {
            field: "title".into(),
            reason: "must be 1–200 characters".into(),
        });
    }
    if let Some(url) = &fields.doc_url {
        if !url.is_empty() && !validate::is_valid_doc_url(url) {
            errors.push(FieldError {
                field: "doc_url".into(),
                reason: "must be an http(s) URL".into(),
            });
        }
    }
    if let Some(branch) = fields.git_branch.as_mut() {
        if let Err(why) = validate::validate_git_branch(branch) {
            errors.push(FieldError {
                field: "git_branch".into(),
                reason: why.into(),
            });
        }
        *branch = branch.trim().to_string();
    }
    match validate::validate_commit_hash(fields.commit_hash.as_deref().unwrap_or("")) {
        Ok(normalized) => fields.commit_hash = normalized, // ""/blank → None
        Err(why) => {
            errors.push(FieldError {
                field: "commit_hash".into(),
                reason: why.into(),
            });
        }
    }
    if let Some(d) = &fields.description {
        if d.len() > 20_000 {
            errors.push(FieldError {
                field: "description".into(),
                reason: "must be at most 20000 characters".into(),
            });
        }
    }
    if !validate::TASK_CATEGORIES.contains(&fields.category.as_str()) {
        errors.push(FieldError {
            field: "category".into(),
            reason: "must be a known category".into(),
        });
    }
    if !validate::PRIORITIES.contains(&fields.priority.as_str()) {
        errors.push(FieldError {
            field: "priority".into(),
            reason: "must be a known priority".into(),
        });
    }
    if let Some(person) = &fields.assigned_person {
        if person.len() > 100 {
            errors.push(FieldError {
                field: "assigned_person".into(),
                reason: "must be at most 100 characters".into(),
            });
        }
    }
    let date_names = [
        "assigned_date",
        "start_date",
        "target_end_date",
        "actual_end_date",
    ];
    for (name, d) in date_names.iter().zip(&fields.dates) {
        if let Some(value) = d {
            if !validate::is_valid_date(value) {
                errors.push(FieldError {
                    field: (*name).into(),
                    reason: "must be YYYY-MM-DD".into(),
                });
            }
        }
    }
    if !(0..=100).contains(&fields.progress) {
        errors.push(FieldError {
            field: "progress".into(),
            reason: "must be 0–100".into(),
        });
    }
    for (name, text) in [
        ("result_summary", &fields.result_summary),
        ("notes_blockers", &fields.notes_blockers),
    ] {
        if let Some(value) = text {
            if value.len() > 20_000 {
                errors.push(FieldError {
                    field: name.into(),
                    reason: "must be at most 20000 characters".into(),
                });
            }
        }
    }

    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    Ok((
        title,
        fields.git_branch.clone().unwrap_or_default(),
        fields.commit_hash.clone(),
    ))
}

/// Next auto task number: `T-` + (max existing sequence + 1), zero-padded
/// to 4 digits (SRS A-04, OQ-008 global sequence).
async fn next_task_number(db: &sqlx::SqlitePool) -> Result<String, AppError> {
    let max_seq: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(CAST(SUBSTR(task_number, 3) AS INTEGER))
             FROM tasks WHERE task_number LIKE 'T-%'",
    )
    .fetch_one(db)
    .await?;
    let next = max_seq.unwrap_or(0) + 1;
    Ok(format!("T-{:04}", next))
}

/// `POST /api/tasks` (API-009) → 201.
pub async fn create_task(
    State(app): State<AppState>,
    Json(input): Json<TaskCreate>,
) -> Result<(StatusCode, Json<Task>), AppError> {
    // New tasks may only start as TODO (SRS FR-003).
    if input.status != "TODO" {
        return Err(AppError::Validation(vec![FieldError {
            field: "status".into(),
            reason: "new tasks must start as TODO".into(),
        }]));
    }
    // Group the shared fields into `TaskFields` (one argument instead of
    // twelve) and validate them all together.
    let mut fields = TaskFields {
        title: input.title.clone(),
        doc_url: input.doc_url.clone(),
        git_branch: input.git_branch.clone(),
        description: input.description.clone(),
        category: input.category.clone(),
        priority: input.priority.clone(),
        assigned_person: input.assigned_person.clone(),
        dates: [
            input.assigned_date.clone(),
            input.start_date.clone(),
            input.target_end_date.clone(),
            input.actual_end_date.clone(),
        ],
        progress: input.progress,
        commit_hash: input.commit_hash.clone(),
        result_summary: input.result_summary.clone(),
        notes_blockers: input.notes_blockers.clone(),
    };
    let (title, branch, commit) = task_field_errors(&mut fields)?;

    // The task must point at an existing project (SRS FR-003, FK RESTRICT).
    let project_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects WHERE id = ?")
        .bind(input.project_id)
        .fetch_one(&app.db)
        .await?;
    if project_exists == 0 {
        return Err(AppError::NotFound("project"));
    }

    // task_number: explicit (validated) or auto-generated.
    let task_number = match &input.task_number {
        Some(explicit) if !explicit.trim().is_empty() => {
            let number = explicit.trim().to_string();
            if number.len() > 64 {
                return Err(AppError::Validation(vec![FieldError {
                    field: "task_number".into(),
                    reason: "must be at most 64 characters".into(),
                }]));
            }
            number
        }
        _ => next_task_number(&app.db).await?,
    };

    let result = sqlx::query(
        "INSERT INTO tasks (task_number, project_id, title, doc_url, git_branch,
                            description, category, priority, assigned_person,
                            assigned_date, start_date, target_end_date, actual_end_date,
                            status, progress, commit_hash, result_summary, notes_blockers)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(task_number.clone())
    .bind(input.project_id)
    .bind(title)
    .bind(input.doc_url.as_deref().unwrap_or_default())
    .bind(branch)
    .bind(input.description.as_deref().unwrap_or_default())
    .bind(input.category)
    .bind(input.priority)
    .bind(input.assigned_person.as_deref().unwrap_or_default())
    .bind(input.assigned_date)
    .bind(input.start_date)
    .bind(input.target_end_date)
    .bind(input.actual_end_date)
    .bind(input.status)
    .bind(input.progress)
    .bind(commit)
    .bind(input.result_summary.as_deref().unwrap_or_default())
    .bind(input.notes_blockers.as_deref().unwrap_or_default())
    .execute(&app.db)
    .await;

    match result {
        Err(sqlx::Error::Database(db_err)) if db_err.message().contains("UNIQUE") => {
            return Err(AppError::Conflict {
                code: "CONFLICT",
                message: format!("task number '{task_number}' is already in use"),
            });
        }
        other => {
            other?; // real DB failure → 500
        }
    }

    let inserted_id: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
        .fetch_one(&app.db)
        .await?;
    let task = get_task(State(app.clone()), Path(inserted_id)).await?;
    Ok((StatusCode::CREATED, task))
}

/// `PUT /api/tasks/:id` (API-011) → 200.
///
/// The interesting rule here is the **status transition check** (SRS
/// FR-003): only the `allowed_next_statuses` table decides what may move
/// where; anything else is 409 `INVALID_TRANSITION`.
pub async fn update_task(
    State(app): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<TaskUpdate>,
) -> Result<Json<Task>, AppError> {
    // Current state first — needed for the transition check + 404.
    let current: Task = get_task(State(app.clone()), Path(id)).await?.0;

    // Group the shared fields into `TaskFields` (one argument instead of
    // twelve) and validate them all together. Missing optional fields fall
    // back to the stored values (a partial update like `{"status": ...}`
    // must not clobber the row).
    let mut fields = TaskFields {
        title: if input.title.is_empty() {
            current.title.clone()
        } else {
            input.title.clone()
        },
        doc_url: input
            .doc_url
            .clone()
            .filter(|url| !url.is_empty())
            .or_else(|| {
                let v = current.doc_url.clone();
                if v.is_empty() {
                    None
                } else {
                    Some(v)
                }
            }),
        git_branch: input
            .git_branch
            .clone()
            .filter(|branch| !branch.is_empty())
            .or_else(|| {
                let value = current.git_branch.clone();
                if value.is_empty() {
                    None
                } else {
                    Some(value)
                }
            }),
        description: input
            .description
            .clone()
            .filter(|d| !d.is_empty())
            .or_else(|| {
                let v = current.description.clone();
                if v.is_empty() {
                    None
                } else {
                    Some(v)
                }
            }),
        category: input.category.clone(),
        priority: input.priority.clone(),
        assigned_person: input
            .assigned_person
            .clone()
            .filter(|value| !value.is_empty())
            .or_else(|| {
                let stored = current.assigned_person.clone();
                if stored.is_empty() {
                    None
                } else {
                    Some(stored)
                }
            }),
        dates: [
            input
                .assigned_date
                .clone()
                .or(current.assigned_date.clone()),
            input.start_date.clone().or(current.start_date.clone()),
            input
                .target_end_date
                .clone()
                .or(current.target_end_date.clone()),
            input
                .actual_end_date
                .clone()
                .or(current.actual_end_date.clone()),
        ],
        progress: input.progress,
        commit_hash: input
            .commit_hash
            .clone()
            .filter(|hash| !hash.trim().is_empty())
            .or_else(|| current.commit_hash.clone()),
        result_summary: input
            .result_summary
            .clone()
            .filter(|v| !v.is_empty())
            .or_else(|| {
                let stored = current.result_summary.clone();
                if stored.is_empty() {
                    None
                } else {
                    Some(stored)
                }
            }),
        notes_blockers: input
            .notes_blockers
            .clone()
            .filter(|v| !v.is_empty())
            .or_else(|| {
                let stored = current.notes_blockers.clone();
                if stored.is_empty() {
                    None
                } else {
                    Some(stored)
                }
            }),
    };
    let (title, branch, commit) = task_field_errors(&mut fields)?;

    // Status transitions (SRS FR-003). A missing/empty status is a no-op
    // (partial update keeps the stored status); an explicit different
    // status must be a legal transition.
    let new_status = if input.status.is_empty() {
        current.status.clone()
    } else {
        if input.status != current.status
            && !allowed_next_statuses(&current.status).contains(&input.status.as_str())
        {
            return Err(AppError::Conflict {
                code: "INVALID_TRANSITION",
                message: format!(
                    "{:?} → {:?} is not an allowed transition",
                    current.status, input.status
                ),
            });
        }
        input.status.clone()
    };
    let input = TaskUpdate {
        status: new_status.clone(),
        ..input
    };

    // COMPLETED auto-rules (A-05): progress → 100, actual_end_date fills
    // with today when still empty.
    let (progress, actual_end_date) = if input.status == "COMPLETED" {
        (
            100,
            input
                .actual_end_date
                .clone()
                .or(Some(validate::today_local())),
        )
    } else {
        (input.progress, input.actual_end_date.clone())
    };

    let project_id = input.project_id.unwrap_or(current.project_id);
    let project_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects WHERE id = ?")
        .bind(project_id)
        .fetch_one(&app.db)
        .await?;
    if project_exists == 0 {
        return Err(AppError::NotFound("project"));
    }

    // Bind from `fields`/`current` (the merged view) instead of the raw
    // request body — otherwise an absent optional field would wipe the
    // stored value (e.g. `{"status": ...}` blanking the title).
    sqlx::query(
        "UPDATE tasks SET project_id = ?, title = ?, doc_url = ?, git_branch = ?,
             description = ?, category = ?, priority = ?, assigned_person = ?,
             assigned_date = ?, start_date = ?, target_end_date = ?, actual_end_date = ?,
             status = ?, progress = ?, commit_hash = ?, result_summary = ?,
             notes_blockers = ?,
             updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?",
    )
    .bind(project_id)
    .bind(&title)
    .bind(fields.doc_url.as_deref().unwrap_or_default())
    .bind(branch)
    .bind(fields.description.as_deref().unwrap_or_default())
    .bind(fields.category)
    .bind(fields.priority)
    .bind(fields.assigned_person.as_deref().unwrap_or_default())
    .bind(fields.dates[0].clone())
    .bind(fields.dates[1].clone())
    .bind(fields.dates[2].clone())
    .bind(actual_end_date)
    .bind(&new_status)
    .bind(progress)
    .bind(commit)
    .bind(fields.result_summary.as_deref().unwrap_or_default())
    .bind(fields.notes_blockers.as_deref().unwrap_or_default())
    .bind(id)
    .execute(&app.db)
    .await?;

    get_task(State(app), Path(id)).await
}

/// `DELETE /api/tasks/:id` (API-012) → 204.
///
/// The DB cascade (ON DELETE CASCADE on work_logs + attachments) removes
/// dependent rows in the same statement — no app code needed. (Phase 3
/// adds attachment-file cleanup on top of this.)
pub async fn delete_task(
    State(app): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let deleted = sqlx::query("DELETE FROM tasks WHERE id = ?")
        .bind(id)
        .execute(&app.db)
        .await?;
    if deleted.rows_affected() == 0 {
        return Err(AppError::NotFound("task"));
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Dashboard (API-002, SRS FR-001 calculation rules)
// ---------------------------------------------------------------------------

/// `GET /api/dashboard` — all KPIs computed by the backend (the frontend
/// never calculates business metrics, Phase 2 brief §7).
pub async fn dashboard(State(app): State<AppState>) -> Result<Json<DashboardResponse>, AppError> {
    let db = &app.db;
    let today = validate::today_local();

    let total_projects: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM projects")
        .fetch_one(db)
        .await?;
    let total_tasks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks")
        .fetch_one(db)
        .await?;

    // Counts per status/priority: one tiny query each (6 + 4). Simple and
    // readable — each is an index scan.
    let mut tasks_by_status = StatusCounts {
        todo: 0,
        in_progress: 0,
        in_review: 0,
        blocked: 0,
        completed: 0,
        cancelled: 0,
    };
    for (status, slot) in [
        ("TODO", &mut tasks_by_status.todo),
        ("IN_PROGRESS", &mut tasks_by_status.in_progress),
        ("IN_REVIEW", &mut tasks_by_status.in_review),
        ("BLOCKED", &mut tasks_by_status.blocked),
        ("COMPLETED", &mut tasks_by_status.completed),
        ("CANCELLED", &mut tasks_by_status.cancelled),
    ] {
        *slot = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE status = ?")
            .bind(status)
            .fetch_one(db)
            .await?;
    }

    let tasks_by_priority = PriorityCounts {
        low: sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE priority = 'LOW'")
            .fetch_one(db)
            .await?,
        medium: sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE priority = 'MEDIUM'")
            .fetch_one(db)
            .await?,
        high: sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE priority = 'HIGH'")
            .fetch_one(db)
            .await?,
        critical: sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE priority = 'CRITICAL'")
            .fetch_one(db)
            .await?,
    };

    // Overdue (A-01): target_end_date < today AND not terminal.
    let overdue: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM tasks
         WHERE target_end_date IS NOT NULL
           AND target_end_date < ?
           AND status NOT IN ('COMPLETED', 'CANCELLED')",
    )
    .bind(today.clone())
    .fetch_one(db)
    .await?;

    // Weekly activity: 7 days ending today (0-minute days included).
    let mut days = Vec::new();
    let mut weekly_total = 0i64;
    for offset in (0..7).rev() {
        let date = validate::days_ago_date(offset as i64);
        let row: (i64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(duration_minutes), 0), COUNT(*)
             FROM work_logs WHERE activity_date = ?",
        )
        .bind(date.clone())
        .fetch_one(db)
        .await?;
        weekly_total += row.0;
        days.push(ActivityDay {
            date,
            minutes: row.0,
            log_count: row.1,
        });
    }

    let total_work_minutes: i64 =
        sqlx::query_scalar("SELECT COALESCE(SUM(duration_minutes), 0) FROM work_logs")
            .fetch_one(db)
            .await?;
    let total_work_logs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM work_logs")
        .fetch_one(db)
        .await?;

    let recent_activities: Vec<RecentActivity> = sqlx::query_as(
        "SELECT wl.id AS work_log_id, wl.activity_date, wl.description,
                wl.duration_minutes, t.title AS task_title, t.task_number,
                p.name AS project_name
         FROM work_logs wl
         JOIN tasks t ON t.id = wl.task_id
         JOIN projects p ON p.id = t.project_id
         ORDER BY wl.activity_date DESC, wl.id DESC
         LIMIT 10",
    )
    .fetch_all(db)
    .await?;

    let recent_tasks: Vec<Task> = sqlx::query_as(
        "SELECT t.*, 0 AS total_minutes FROM tasks t ORDER BY t.updated_at DESC LIMIT 10",
    )
    .fetch_all(db)
    .await?;

    let project_overview: Vec<ProjectOverview> = sqlx::query_as(
        "SELECT p.id AS project_id, p.name,
               (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.id) AS task_total,
               (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.id AND t.status = 'IN_PROGRESS') AS in_progress,
               (SELECT COUNT(*) FROM tasks t WHERE t.project_id = p.id AND t.status = 'COMPLETED') AS completed,
               COALESCE((SELECT SUM(dl.duration_minutes) FROM work_logs dl
                         JOIN tasks t2 ON t2.id = dl.task_id WHERE t2.project_id = p.id), 0) AS total_minutes
         FROM projects p
         ORDER BY p.name",
    )
    .fetch_all(db)
    .await?;

    // Capture the two fields we need before moving the struct in.
    let in_progress = tasks_by_status.in_progress;
    let completed = tasks_by_status.completed;

    Ok(Json(DashboardResponse {
        total_projects,
        total_tasks,
        tasks_by_status,
        tasks_by_priority,
        in_progress,
        completed,
        overdue,
        weekly_activity: WeeklyActivity {
            total_minutes: weekly_total,
            days,
        },
        total_work_minutes,
        total_work_logs,
        recent_activities,
        recent_tasks,
        project_overview,
    }))
}

// ---------------------------------------------------------------------------
// Settings (API-025/026) — theme persistence (Phase 2 Feature D)
// ---------------------------------------------------------------------------

/// `GET /api/settings` — defaults merged with stored values.
pub async fn get_settings(State(app): State<AppState>) -> Result<Json<SettingsResponse>, AppError> {
    let mut theme = "dark".to_string();
    let mut default_report_format = "pdf".to_string();
    for (key, value) in
        sqlx::query_as::<_, (String, String)>("SELECT key, value FROM application_settings")
            .fetch_all(&app.db)
            .await?
    {
        match key.as_str() {
            "theme" => theme = value,
            "default_report_format" => default_report_format = value,
            _ => {} // closed key set (SRS FR-011); unknown keys stay put
        }
    }
    Ok(Json(SettingsResponse {
        theme,
        default_report_format,
    }))
}

/// `PUT /api/settings` — upsert the provided subset. Invalid values →
/// 422 (the brief: only `dark`/`light` accepted for theme).
pub async fn put_settings(
    State(app): State<AppState>,
    Json(input): Json<SettingsInput>,
) -> Result<Json<SettingsResponse>, AppError> {
    let mut errors: Vec<FieldError> = Vec::new();
    if let Some(theme) = &input.theme {
        if !validate::THEMES.iter().any(|allowed| allowed == theme) {
            errors.push(FieldError {
                field: "theme".into(),
                reason: "must be 'dark' or 'light'".into(),
            });
        }
    }
    if let Some(format) = &input.default_report_format {
        if !validate::REPORT_FORMATS
            .iter()
            .any(|allowed| allowed == format)
        {
            errors.push(FieldError {
                field: "default_report_format".into(),
                reason: "must be 'pdf', 'xlsx' or 'markdown'".into(),
            });
        }
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    // `ON CONFLICT ... DO UPDATE` = one-statement upsert (insert if the
    // key is new, update if it exists).
    for (key, value) in [
        ("theme", input.theme.as_deref()),
        (
            "default_report_format",
            input.default_report_format.as_deref(),
        ),
    ] {
        if let Some(value) = value {
            sqlx::query(
                "INSERT INTO application_settings (key, value, updated_at)
                 VALUES (?, ?, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
                 ON CONFLICT (key) DO UPDATE SET
                     value = excluded.value,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
            )
            .bind(key)
            .bind(value)
            .execute(&app.db)
            .await?;
        }
    }

    get_settings(State(app)).await
}

// ---------------------------------------------------------------------------
// Phase 3 — Work Logs (API-013…016)
// ---------------------------------------------------------------------------

/// `GET /api/tasks/:id/logs` — per-task history with period filter
/// (SRS FR-005/FR-006). Unknown task → 404.
pub async fn list_work_logs(
    State(app): State<AppState>,
    Path(task_id): Path<i64>,
    Query(q): Query<WorkLogQuery>,
) -> Result<Json<Paged<WorkLog>>, AppError> {
    // The task must exist first (404 before any log query).
    let task_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_one(&app.db)
        .await?;
    if task_exists == 0 {
        return Err(AppError::NotFound("task"));
    }

    // Whitelisted sort column + order (identifiers can't be bound in SQL).
    let sort_column = match q.sort.as_deref() {
        Some("created_at") => "created_at",
        _ => "activity_date", // default per API-013
    };
    let order = if q.order.as_deref() == Some("desc") {
        "DESC"
    } else {
        "ASC"
    };
    let page = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(50).clamp(1, 200);

    fn push_log_filters(qb: &mut QueryBuilder<Sqlite>, task_id: i64, q: &WorkLogQuery) {
        qb.push(" AND task_id = ")
            .push_bind(task_id)
            .push(" AND 1=1");
        if let Some(from) = &q.from {
            qb.push(" AND activity_date >= ").push_bind(from.clone());
        }
        if let Some(to) = &q.to {
            qb.push(" AND activity_date <= ").push_bind(to.clone());
        }
    }

    let mut count_query = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM work_logs WHERE 1=1");
    push_log_filters(&mut count_query, task_id, &q);
    let total_row: (i64,) = count_query.build_query_as().fetch_one(&app.db).await?;
    let total = total_row.0;

    let mut items_query = QueryBuilder::<Sqlite>::new("SELECT * FROM work_logs WHERE 1=1");
    push_log_filters(&mut items_query, task_id, &q);
    items_query.push(format!(" ORDER BY {sort_column} {order} LIMIT "));
    items_query
        .push_bind(per_page)
        .push(" OFFSET ")
        .push_bind((page - 1) * per_page);
    let items: Vec<WorkLog> = items_query.build_query_as().fetch_all(&app.db).await?;

    Ok(Json(Paged {
        items,
        page,
        per_page,
        total,
    }))
}

/// `POST /api/tasks/:id/logs` — add a log to an existing task (API-014).
/// Same-day duplicates are allowed (SRS A-02: no overlap restriction).
pub async fn create_work_log(
    State(app): State<AppState>,
    Path(task_id): Path<i64>,
    Json(input): Json<WorkLogCreate>,
) -> Result<(StatusCode, Json<WorkLog>), AppError> {
    // 1. Parent task must exist (404).
    let task_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_one(&app.db)
        .await?;
    if task_exists == 0 {
        return Err(AppError::NotFound("task"));
    }

    // 2. Validate all fields at once (422 with the full details[]).
    let errors = validate::validate_work_log_fields(
        &input.activity_date,
        &input.description,
        input.duration_minutes,
    );
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let description = input.description.trim().to_string();

    // 3. INSERT, then read the fresh row back for the 201 response.
    sqlx::query(
        "INSERT INTO work_logs (task_id, activity_date, description, duration_minutes)
         VALUES (?, ?, ?, ?)",
    )
    .bind(task_id)
    .bind(&input.activity_date)
    .bind(&description)
    .bind(input.duration_minutes)
    .execute(&app.db)
    .await?;
    let inserted_id: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
        .fetch_one(&app.db)
        .await?;

    let log: WorkLog = sqlx::query_as("SELECT * FROM work_logs WHERE id = ?")
        .bind(inserted_id)
        .fetch_one(&app.db)
        .await?;
    Ok((StatusCode::CREATED, Json(log)))
}

/// `PUT /api/logs/:id` — edit a log. `task_id` is immutable: sending it
/// is a 422 (SRS FR-005).
pub async fn update_work_log(
    State(app): State<AppState>,
    Path(log_id): Path<i64>,
    Json(input): Json<WorkLogUpdate>,
) -> Result<Json<WorkLog>, AppError> {
    if input.task_id.is_some() {
        return Err(AppError::Validation(vec![FieldError {
            field: "task_id".into(),
            reason: "a work log's task association is immutable".into(),
        }]));
    }

    // The log must exist first (404).
    get_work_log_row(&app, log_id).await?;

    let errors = validate::validate_work_log_fields(
        &input.activity_date,
        &input.description,
        input.duration_minutes,
    );
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    let description = input.description.trim().to_string();

    sqlx::query(
        "UPDATE work_logs SET activity_date = ?, description = ?, duration_minutes = ?,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?",
    )
    .bind(&input.activity_date)
    .bind(&description)
    .bind(input.duration_minutes)
    .bind(log_id)
    .execute(&app.db)
    .await?;

    // Re-read the row we just wrote (fresh `updated_at`).
    let log: WorkLog = get_work_log_row(&app, log_id).await?;
    Ok(Json(log))
}

/// `DELETE /api/logs/:id` → 204 | 404 (API-016).
pub async fn delete_work_log(
    State(app): State<AppState>,
    Path(log_id): Path<i64>,
) -> Result<StatusCode, AppError> {
    get_work_log_row(&app, log_id).await?; // 404 when unknown
    sqlx::query("DELETE FROM work_logs WHERE id = ?")
        .bind(log_id)
        .execute(&app.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Read one work log row, or 404.
async fn get_work_log_row(app: &AppState, log_id: i64) -> Result<WorkLog, AppError> {
    let log: Option<WorkLog> = sqlx::query_as("SELECT * FROM work_logs WHERE id = ?")
        .bind(log_id)
        .fetch_optional(&app.db)
        .await?;
    log.ok_or(AppError::NotFound("work log"))
}

// ---------------------------------------------------------------------------
// Phase 3 — Attachments (API-017…020)
// ---------------------------------------------------------------------------

/// `GET /api/tasks/:id/attachments` — the (≤20) rows for a task.
pub async fn list_attachments(
    State(app): State<AppState>,
    Path(task_id): Path<i64>,
) -> Result<Json<Vec<Attachment>>, AppError> {
    let task_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_one(&app.db)
        .await?;
    if task_exists == 0 {
        return Err(AppError::NotFound("task"));
    }
    let items: Vec<Attachment> = sqlx::query_as(
        "SELECT * FROM attachments WHERE task_id = ? ORDER BY uploaded_at DESC, id DESC",
    )
    .bind(task_id)
    .fetch_all(&app.db)
    .await?;
    Ok(Json(items))
}

/// `POST /api/tasks/:id/attachments` — multipart upload (API-018).
///
/// Failure ladder (SRS FR-007): unknown task → 404; missing field →
/// 422; cap of 20 files → 409 CONFLICT; extension not allowed → 415;
/// size over the limit → 413 (file bytes discarded, no row, no file);
/// disk problem → 500 STORAGE_ERROR (written bytes removed, no row).
pub async fn upload_attachment(
    State(app): State<AppState>,
    Path(task_id): Path<i64>,
    mut multipart: axum::extract::Multipart,
) -> Result<(StatusCode, Json<Attachment>), AppError> {
    // 1. Parent task must exist.
    let task_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_one(&app.db)
        .await?;
    if task_exists == 0 {
        return Err(AppError::NotFound("task"));
    }

    // 2. The task may hold at most 20 attachments (A-07).
    let current_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM attachments WHERE task_id = ?")
            .bind(task_id)
            .fetch_one(&app.db)
            .await?;
    if current_count >= app.config.limits.max_attachments_per_task as i64 {
        return Err(AppError::Conflict {
            code: "CONFLICT",
            message: format!(
                "task already has the maximum {} attachments",
                app.config.limits.max_attachments_per_task
            ),
        });
    }

    // 3+4+5. Walk the multipart body looking for the `file` part, check
    //    its extension up front (415 from metadata, before any bytes),
    //    and stream the bytes with a hard cap: the moment the buffer
    //    passes the limit we stop reading (413) — the rest of the body
    //    is discarded and nothing is written to disk.
    let max_bytes = app.config.limits.max_upload_mb as usize * 1024 * 1024;
    let mut data: Vec<u8> = Vec::with_capacity(1024);
    let mut extension: String = String::new();
    let mut filename: String = String::new();
    let mut file_found = false;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|error| AppError::Internal(format!("malformed multipart body: {error}")))?
    {
        if field.name().unwrap_or("") != "file" {
            // The API accepts a single `file` field; ignore anything else.
            continue;
        }
        file_found = true;
        filename = field.file_name().unwrap_or("").to_string();
        extension = filename
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();
        if !validate::ALLOWED_EXTENSIONS.contains(&extension.as_str()) {
            return Err(AppError::UnsupportedFileType {
                extension: if extension.is_empty() {
                    "unknown".to_string()
                } else {
                    extension.clone()
                },
            });
        }
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|error| AppError::Internal(format!("reading upload failed: {error}")))?
        {
            data.extend_from_slice(&chunk);
            if data.len() > max_bytes {
                // Oversized: discard and reject — no row, no file.
                return Err(AppError::FileTooLarge);
            }
        }
    }
    if !file_found {
        return Err(AppError::Validation(vec![FieldError {
            field: "file".into(),
            reason: "multipart body must contain a \"file\" field".into(),
        }]));
    }
    // MIME type comes from the validated extension, never from the
    // client's content-type header.
    let content_type = validate::content_type_for_extension(&extension)
        .expect("allow-listed extension always has a content type");

    // 6. The ORIGINAL name is sanitized metadata only; the on-disk name
    //    is a server-generated UUID (SRS FR-007 sanitization rule).
    let original_name = validate::sanitize_filename(&filename);
    let storage_key = validate::new_storage_key(task_id, &extension);
    let file_path = format!("{}/{}", app.config.attachment_dir, storage_key);

    // 7. Write the file, THEN the row. If the row insert fails, remove
    //    the file we just wrote (no orphan on upload).
    if let Some(parent) = std::path::Path::new(&file_path).parent() {
        std::fs::create_dir_all(parent).map_err(|error| AppError::Storage(error.to_string()))?;
    }
    std::fs::write(&file_path, &data).map_err(|error| AppError::Storage(error.to_string()))?;

    sqlx::query(
        "INSERT INTO attachments
             (task_id, filename_original, storage_key, size_bytes, content_type)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(task_id)
    .bind(&original_name)
    .bind(&storage_key)
    .bind(data.len() as i64)
    .bind(content_type)
    .execute(&app.db)
    .await
    .inspect_err(|_error| {
        // Database failed: roll the file back so no orphan remains.
        let _ = std::fs::remove_file(&file_path);
    })?;

    let attachment: Attachment = sqlx::query_as("SELECT * FROM attachments WHERE storage_key = ?")
        .bind(&storage_key)
        .fetch_one(&app.db)
        .await?;
    Ok((StatusCode::CREATED, Json(attachment)))
}

/// `GET /api/attachments/:id` — download (API-019). Streams the file with
/// the stored content type and a re-sanitized download name.
pub async fn download_attachment(
    State(app): State<AppState>,
    Path(attachment_id): Path<i64>,
) -> Result<axum::response::Response, AppError> {
    let row: Option<Attachment> = sqlx::query_as("SELECT * FROM attachments WHERE id = ?")
        .bind(attachment_id)
        .fetch_optional(&app.db)
        .await?;
    let row = row.ok_or(AppError::NotFound("attachment"))?;

    // Resolve the path from metadata and PROVE it stays inside the
    // attachments directory (defense in depth on top of the UUID names).
    let base_dir = std::path::absolute(&app.config.attachment_dir)
        .map_err(|error| AppError::Storage(error.to_string()))?;
    let file_path = base_dir.join(&row.storage_key);
    let inside_storage = file_path.starts_with(&base_dir);
    if !inside_storage {
        // Never happens with generated keys; refuse anyway.
        return Err(AppError::Storage(
            "resolved path escapes the storage directory".to_string(),
        ));
    }

    let bytes = match std::fs::read(&file_path) {
        Ok(bytes) => bytes,
        // Row exists but the file is gone: API-019 says 404 STORAGE_ERROR,
        // keep the row.
        Err(_) => return Err(AppError::FileMissing),
    };

    // Re-sanitize the original name for the Content-Disposition header.
    let download_name = validate::sanitize_filename(&row.filename_original);
    let response = axum::response::Response::builder()
        .header(axum::http::header::CONTENT_TYPE, row.content_type.as_str())
        .header(axum::http::header::CONTENT_LENGTH, bytes.len().to_string())
        .header(
            axum::http::header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{download_name}\""),
        )
        .body(axum::body::Body::from(bytes))
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(response)
}

/// `DELETE /api/attachments/:id` — row + file, best effort (API-020):
/// the row removal is the source of truth; a failing file removal is
/// logged, not an error.
pub async fn delete_attachment(
    State(app): State<AppState>,
    Path(attachment_id): Path<i64>,
) -> Result<StatusCode, AppError> {
    let row: Option<Attachment> = sqlx::query_as("SELECT * FROM attachments WHERE id = ?")
        .bind(attachment_id)
        .fetch_optional(&app.db)
        .await?;
    let row = row.ok_or(AppError::NotFound("attachment"))?;

    sqlx::query("DELETE FROM attachments WHERE id = ?")
        .bind(attachment_id)
        .execute(&app.db)
        .await?;

    // Best-effort file cleanup, confined to the storage directory.
    let file_path = std::path::Path::new(&app.config.attachment_dir).join(&row.storage_key);
    if file_path.starts_with(std::path::absolute(&app.config.attachment_dir).unwrap_or_default()) {
        if let Err(error) = std::fs::remove_file(&file_path) {
            tracing::warn!(
                task_id = row.task_id,
                attachment_id = attachment_id,
                "attachment file removal failed (orphan remains): {error}"
            );
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    //! Unit tests for the handlers themselves (no network, no database).
    use super::*;

    #[test]
    fn health_body_matches_the_approved_shape() {
        // `health` is async but does no I/O, so a tiny local runtime is
        // enough to run it in a plain unit test.
        let response = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build test runtime")
            .block_on(health());
        let body = response.0;
        assert!(body.success);
        assert_eq!(body.message, "Personal SDLC Tracker API is running");
    }

    #[test]
    fn status_transitions_follow_the_srs_table() {
        assert!(allowed_next_statuses("TODO").contains(&"IN_PROGRESS"));
        assert!(!allowed_next_statuses("TODO").contains(&"COMPLETED"));
        assert!(allowed_next_statuses("IN_REVIEW").contains(&"IN_PROGRESS")); // rework
        assert!(allowed_next_statuses("COMPLETED").is_empty()); // terminal
        assert!(allowed_next_statuses("CANCELLED").is_empty()); // terminal
    }
}
