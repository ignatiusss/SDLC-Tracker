//! Phase 4 — Reporting & Export (SRS FR-010, API-022…024).
//!
//! All three formats (Markdown, XLSX, PDF) render ONE shared in-memory
//! dataset (`ReportData`), so content parity between formats is
//! structural — the renderers never touch the database themselves.
//!
//! Data set (inclusion rule A-06): a task is in scope when it has >= 1
//! work log inside the period **or** it is open (not COMPLETED/CANCELLED)
//! and was created/updated inside the period. Work-log rows are the
//! logs of in-scope tasks whose `activity_date` falls in the period.
//!
//! Range rules (API-022): `from`/`to` inclusive, both optional; when
//! omitted the defaults are Monday of the current ISO week .. today
//! (A-09). Malformed date, `from > to`, or a span over 370 days -> 400.
//!
//! Renderers:
//! - Markdown: string assembly only (FR-010 — no external library).
//! - XLSX: `rust_xlsxwriter` (ADR-005), three sheets (API-023).
//! - PDF: `printpdf` (ADR-006) — A4 portrait, 10 pt, repeating table
//!   header, no row split across pages, page numbers (BACKEND_ARCH §1).

use axum::extract::{Query, State};
use axum::http::header;
use axum::response::Response;
use axum::Json;
use chrono::{Datelike, NaiveDate};
use printpdf::{
    BuiltinFont, Color, Line, LinePoint, Mm, Op, PaintMode, PdfDocument, PdfFontHandle, PdfPage,
    PdfSaveOptions, PdfWarnMsg, Point, Pt, Rgb, TextItem,
};
use rust_xlsxwriter::{Format, Workbook};
use sqlx::SqlitePool;

use crate::errors::AppError;
use crate::models::AppState;

/// Query shape of API-022/023/024 (`from`, `to` — both optional).
#[derive(serde::Deserialize)]
pub struct ReportQuery {
    pub from: Option<String>,
    pub to: Option<String>,
}

/// Max allowed period length (API-022: span > 370 days -> 400).
const MAX_RANGE_DAYS: i64 = 370;

// ---------------------------------------------------------------------------
// Range validation
// ---------------------------------------------------------------------------

/// A validated report period, both dates inclusive.
#[derive(Debug, Clone)]
pub struct ReportRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// True when the caller omitted the dates and the A-09 defaults
    /// (current ISO week .. today) were applied — the report shows it.
    pub used_defaults: bool,
}

/// Parse + validate the `from`/`to` query parameters (API-022 rules).
pub fn resolve_report_range(query: &ReportQuery) -> Result<ReportRange, AppError> {
    match (&query.from, &query.to) {
        // No parameters at all -> the A-09 defaults.
        (None, None) => {
            let today = chrono::Local::now().date_naive();
            let monday =
                today - chrono::TimeDelta::days(today.weekday().num_days_from_monday() as i64);
            Ok(ReportRange {
                from: monday,
                to: today,
                used_defaults: true,
            })
        }
        // At least one side supplied: both must be present and valid.
        (from, to) => {
            let from = from.as_deref().and_then(parse_date).ok_or_else(|| {
                AppError::BadRequest("`from` must be a YYYY-MM-DD date (or omit both dates)".into())
            })?;
            let to = to
                .as_deref()
                .and_then(parse_date)
                .ok_or_else(|| AppError::BadRequest("`to` must be a YYYY-MM-DD date".into()))?;

            if from > to {
                return Err(AppError::BadRequest(
                    "`from` must not be later than `to`".into(),
                ));
            }
            let span_days = (to - from).num_days();
            if span_days > MAX_RANGE_DAYS {
                return Err(AppError::BadRequest(format!(
                    "period is longer than {MAX_RANGE_DAYS} days ({span_days} days)"
                )));
            }
            Ok(ReportRange {
                from,
                to,
                used_defaults: false,
            })
        }
    }
}

/// `YYYY-MM-DD` -> NaiveDate (a real calendar date; `2026-02-30` fails).
fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

// ---------------------------------------------------------------------------
// The shared dataset
// ---------------------------------------------------------------------------

/// One work-log row, as it appears in every report format.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportLog {
    pub activity_date: String,
    pub description: String,
    pub duration_minutes: i64,
    /// The task's human-readable number ("T-0002") for the log detail rows.
    pub task_number: String,
}

/// One in-scope task with its in-period logs (A-06 inclusion).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportTask {
    pub task_number: String,
    pub title: String,
    pub category: String,
    pub priority: String,
    pub status: String,
    pub progress: i64,
    pub git_branch: String,
    pub commit_hash: String,
    pub doc_url: String,
    pub target_end_date: String,
    pub result_summary: String,
    pub notes_blockers: String,
    /// Sum of the task's in-period logs (0 when in scope via the
    /// "open + touched" rule only).
    pub total_minutes: i64,
    pub logs: Vec<ReportLog>,
}

/// One project section of the report (projects sorted by name — FR-010).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportProject {
    pub name: String,
    pub description: String,
    pub tasks: Vec<ReportTask>,
    /// In-period minutes for this project (sum of its in-scope tasks).
    pub minutes: i64,
}

/// The whole report — one dataset, three renderers.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ReportData {
    pub from: String,
    pub to: String,
    pub used_defaults: bool,
    /// UTC ISO-8601 generation timestamp (shown in header + footer).
    pub generated_at: String,
    pub total_tasks: i64,
    pub total_minutes: i64,
    pub total_logs: i64,
    pub projects: Vec<ReportProject>,
}

/// Row shape of the scope query (tasks + their project).
#[derive(sqlx::FromRow)]
struct ScopedTaskRow {
    project_name: String,
    project_description: String,
    task_number: String,
    title: String,
    category: String,
    priority: String,
    status: String,
    progress: i64,
    git_branch: String,
    commit_hash: Option<String>,
    doc_url: String,
    target_end_date: Option<String>,
    result_summary: String,
    notes_blockers: String,
}

/// Row shape of the in-period work-log query.
#[derive(sqlx::FromRow)]
struct ScopedLogRow {
    activity_date: String,
    description: String,
    duration_minutes: i64,
    task_number: String,
}

/// The A-06 rule as SQL. `?` placeholders are bound four times (two dates
/// inside the log check, two dates for created/updated).
const A06_SCOPE: &str = "EXISTS (SELECT 1 FROM work_logs w WHERE w.task_id = t.id
                          AND w.activity_date BETWEEN ? AND ?)
                     OR (t.status NOT IN ('COMPLETED', 'CANCELLED')
                          AND (date(t.created_at) BETWEEN ? AND ?
                               OR date(t.updated_at) BETWEEN ? AND ?))";

/// Load everything a report needs (two small queries, no N+1).
pub async fn load_report_data(
    pool: &SqlitePool,
    range: &ReportRange,
) -> Result<ReportData, AppError> {
    let from = range.from.to_string();
    let to = range.to.to_string();

    // 1. In-scope tasks, grouped under their project (FR-010 order:
    //    projects by name, tasks by task_number within a project).
    let tasks_sql = format!(
        "SELECT p.name AS project_name, p.description AS project_description,
                t.task_number, t.title, t.category, t.priority, t.status,
                t.progress, t.git_branch, t.commit_hash, t.doc_url,
                t.target_end_date, t.result_summary, t.notes_blockers
           FROM tasks t
           JOIN projects p ON p.id = t.project_id
          WHERE {scope}
          ORDER BY p.name COLLATE NOCASE, t.task_number",
        scope = A06_SCOPE
    );
    let task_rows: Vec<ScopedTaskRow> = sqlx::query_as(&tasks_sql)
        .bind(&from)
        .bind(&to)
        .bind(&from)
        .bind(&to)
        .bind(&from)
        .bind(&to)
        .fetch_all(pool)
        .await
        .map_err(|error| AppError::Database(error.to_string()))?;

    // 2. In-period work logs of in-scope tasks, date-ascending (FR-010).
    let logs_sql = format!(
        "SELECT w.activity_date, w.description, w.duration_minutes, t.task_number
           FROM work_logs w
           JOIN tasks t ON t.id = w.task_id
          WHERE w.activity_date BETWEEN ? AND ?
            AND {scope}
          ORDER BY w.activity_date, w.id",
        scope = A06_SCOPE
    );
    let log_rows: Vec<ScopedLogRow> = sqlx::query_as(&logs_sql)
        .bind(&from)
        .bind(&to)
        .bind(&from)
        .bind(&to)
        .bind(&from)
        .bind(&to)
        .fetch_all(pool)
        .await
        .map_err(|error| AppError::Database(error.to_string()))?;

    // Group logs by task_number (both lists are already ordered, so
    // grouping by insertion keeps the FR-010 sort).
    let mut logs_by_task: std::collections::HashMap<String, Vec<ReportLog>> =
        std::collections::HashMap::new();
    for log in &log_rows {
        logs_by_task
            .entry(log.task_number.clone())
            .or_default()
            .push(ReportLog {
                activity_date: log.activity_date.clone(),
                description: log.description.clone(),
                duration_minutes: log.duration_minutes,
                task_number: log.task_number.clone(),
            });
    }

    let mut projects: Vec<ReportProject> = Vec::new();
    let mut total_minutes = 0i64;
    for row in &task_rows {
        let logs = logs_by_task
            .remove(&row.task_number)
            .filter(|logs| !logs.is_empty())
            .unwrap_or_default();
        let task_minutes: i64 = logs.iter().map(|log| log.duration_minutes).sum();
        total_minutes += task_minutes;

        let task = ReportTask {
            task_number: row.task_number.clone(),
            title: row.title.clone(),
            category: row.category.clone(),
            priority: row.priority.clone(),
            status: row.status.clone(),
            progress: row.progress,
            git_branch: row.git_branch.clone(),
            commit_hash: row.commit_hash.clone().unwrap_or_default(),
            doc_url: row.doc_url.clone(),
            target_end_date: row.target_end_date.clone().unwrap_or_default(),
            result_summary: row.result_summary.clone(),
            notes_blockers: row.notes_blockers.clone(),
            total_minutes: task_minutes,
            logs,
        };

        match projects
            .iter_mut()
            .find(|project| project.name == row.project_name)
        {
            Some(project) => {
                project.minutes += task_minutes;
                project.tasks.push(task);
            }
            None => projects.push(ReportProject {
                name: row.project_name.clone(),
                description: row.project_description.clone(),
                tasks: vec![task],
                minutes: task_minutes,
            }),
        }
    }

    Ok(ReportData {
        from: from.clone(),
        to: to.clone(),
        used_defaults: range.used_defaults,
        generated_at: chrono::Utc::now().to_rfc3339(),
        total_tasks: task_rows.len() as i64,
        total_minutes,
        total_logs: log_rows.len() as i64,
        projects,
    })
}

/// "45 min" / "1h 30m" style rendering shared by all formats (one
/// duration format everywhere, brief §3).
pub fn format_minutes(total: i64) -> String {
    let hours = total / 60;
    let minutes = total % 60;
    match (hours, minutes) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m} min"),
    }
}

/// "2026-12-03 .. 2026-12-09" (with the A-09 note when defaulted).
fn range_label(report: &ReportData) -> String {
    if report.used_defaults {
        format!(
            "{} .. {} (defaults: current week .. today)",
            report.from, report.to
        )
    } else {
        format!("{} .. {}", report.from, report.to)
    }
}

// ---------------------------------------------------------------------------
// Markdown renderer (string assembly only — FR-010)
// ---------------------------------------------------------------------------

/// A markdown table cell: pipes escaped, newlines turned into `<br>` so
/// a multi-line description can't break the table (brief §6).
fn md_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', "<br>")
}

/// FR-010 content order: header, summary, per-project task sections with
/// work-log detail rows, footer. An empty period keeps the structure and
/// adds the "No recorded activity" section.
pub fn render_markdown(report: &ReportData) -> String {
    let mut out = String::new();
    out.push_str("# Personal SDLC Tracker — Activity Report\n\n");
    out.push_str(&format!(
        "- **Period:** {}\n- **Generated:** {}\n- **In-scope tasks:** {}\n- **Recorded work:** {} ({} log entries)\n",
        range_label(report),
        report.generated_at,
        report.total_tasks,
        format_minutes(report.total_minutes),
        report.total_logs,
    ));

    out.push_str("\n## Summary\n\n| Project | Tasks in scope | Work logged |\n|---|---|---|\n");
    for project in &report.projects {
        out.push_str(&format!(
            "| {} | {} | {} |\n",
            md_cell(&project.name),
            project.tasks.len(),
            format_minutes(project.minutes)
        ));
    }
    if report.projects.is_empty() {
        out.push_str("\n## No recorded activity\n\nNo tasks or work logs match this period.\n");
    }

    for project in &report.projects {
        out.push_str(&format!("\n## Project: {} \n\n", project.name));
        if !project.description.is_empty() {
            out.push_str(&format!("{}\n\n", project.description));
        }
        out.push_str(
            "| Task | Title | Category | Priority | Status | Progress | Git ref | Work logged |\n",
        );
        out.push_str("|---|---|---|---|---|---|---|---|\n");
        for task in &project.tasks {
            let git_ref = if task.git_branch.is_empty() && task.commit_hash.is_empty() {
                "—".to_string()
            } else {
                format!(
                    "{}{}",
                    task.git_branch,
                    if task.commit_hash.is_empty() {
                        String::new()
                    } else {
                        format!(" @ {}", task.commit_hash)
                    }
                )
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {}% | {} | {} |\n",
                md_cell(&task.task_number),
                md_cell(&task.title),
                md_cell(&task.category),
                md_cell(&task.priority),
                md_cell(&task.status),
                task.progress,
                md_cell(&git_ref),
                format_minutes(task.total_minutes)
            ));
            for log in &task.logs {
                out.push_str(&format!(
                    "| {} | {} | {} | {} |\n",
                    md_cell(&format!("_{}_", log.activity_date)),
                    md_cell(&format!("_{}_", log.task_number)),
                    md_cell(&format!("_{}_", log.description)),
                    format_minutes(log.duration_minutes)
                ));
            }
            if !task.result_summary.is_empty() {
                out.push_str(&format!(
                    "\n- **Result:** {}\n",
                    task.result_summary.replace('\n', " ")
                ));
            }
            if !task.notes_blockers.is_empty() {
                out.push_str(&format!(
                    "\n- **Blockers/notes:** {}\n",
                    task.notes_blockers.replace('\n', " ")
                ));
            }
        }
        out.push_str(&format!(
            "\n**Project total:** {} \n",
            format_minutes(project.minutes)
        ));
    }

    out.push_str(&format!(
        "\n---\n_Generated by Personal SDLC Tracker on {}_\n",
        report.generated_at
    ));
    out
}

// ---------------------------------------------------------------------------
// XLSX renderer (ADR-005; 3 sheets per API-023)
// ---------------------------------------------------------------------------

/// Bold + gray header format, reused for every sheet's first row.
fn xlsx_header_format() -> Format {
    Format::new().set_bold().set_background_color("D9D9D9")
}

/// Real Excel date value (serial number), displayed as yyyy-mm-dd —
/// the brief wants dates stored as dates where the library supports it.
fn xlsx_date_format() -> Format {
    Format::new().set_num_format("yyyy-mm-dd")
}

/// rust_xlsxwriter errors carry no app context — one helper keeps the
/// call sites short.
fn map_xlsx_error(error: rust_xlsxwriter::XlsxError) -> AppError {
    AppError::ExportFailed(format!("xlsx: {error}"))
}

/// API-023 sheet layout: "Summary" + "Tasks" (project grouped) + "Work Logs".
pub fn render_xlsx(report: &ReportData) -> Result<Vec<u8>, AppError> {
    let mut workbook = Workbook::new();
    let header = xlsx_header_format();

    // -- Sheet 1: Summary --------------------------------------------------
    let summary = workbook.add_worksheet();
    // API-023 names the sheets; default names are Sheet1/Sheet2/...
    summary.set_name("Summary").map_err(map_xlsx_error)?;
    summary
        .write_string(0, 0, "Personal SDLC Tracker — Activity Report")
        .map_err(map_xlsx_error)?;
    summary
        .write_string(1, 0, format!("Period: {}", range_label(report)))
        .map_err(map_xlsx_error)?;
    summary
        .write_string(2, 0, format!("Generated: {}", report.generated_at))
        .map_err(map_xlsx_error)?;
    summary
        .write_number(4, 0, report.total_tasks as f64)
        .map_err(map_xlsx_error)?;
    summary
        .write_string(4, 1, "tasks in scope")
        .map_err(map_xlsx_error)?;
    summary
        .write_number(5, 0, report.total_minutes as f64)
        .map_err(map_xlsx_error)?;
    summary
        .write_string(5, 1, "total minutes recorded")
        .map_err(map_xlsx_error)?;
    summary
        .write_number(6, 0, report.total_logs as f64)
        .map_err(map_xlsx_error)?;
    summary
        .write_string(6, 1, "work log entries")
        .map_err(map_xlsx_error)?;
    summary
        .write_string_with_format(8, 0, "Minutes by project", &Format::new().set_bold())
        .map_err(map_xlsx_error)?;
    summary
        .write_string_with_format(9, 0, "Project", &header)
        .map_err(map_xlsx_error)?;
    summary
        .write_string_with_format(9, 1, "Tasks", &header)
        .map_err(map_xlsx_error)?;
    summary
        .write_string_with_format(9, 2, "Minutes", &header)
        .map_err(map_xlsx_error)?;
    // The Summary sheet's rows are written by an explicit `row` index
    // (the write position, not a loop variable), so restructure around
    // `enumerate` to satisfy clippy while keeping the code plain.
    for (offset, project) in report.projects.iter().enumerate() {
        let row = 10 + offset as u32;
        summary
            .write_string(row, 0, project.name.as_str())
            .map_err(map_xlsx_error)?;
        summary
            .write_number(row, 1, project.tasks.len() as f64)
            .map_err(map_xlsx_error)?;
        summary
            .write_number(row, 2, project.minutes as f64)
            .map_err(map_xlsx_error)?;
    }
    summary.set_column_width(0, 30.0).map_err(map_xlsx_error)?;
    summary.set_column_width(1, 14.0).map_err(map_xlsx_error)?;
    summary.set_column_width(2, 12.0).map_err(map_xlsx_error)?;

    // -- Sheet 2: Tasks (project grouped) ----------------------------------
    let tasks_sheet = workbook.add_worksheet();
    tasks_sheet.set_name("Tasks").map_err(map_xlsx_error)?;
    let task_headers = [
        "Project",
        "Task",
        "Title",
        "Category",
        "Priority",
        "Status",
        "Progress",
        "Git branch",
        "Commit hash",
        "Due date",
        "Work logged (min)",
        "Result summary",
        "Blockers/notes",
    ];
    for (col, name) in task_headers.iter().enumerate() {
        tasks_sheet
            .write_string_with_format(0, col as u16, *name, &header)
            .map_err(map_xlsx_error)?;
    }
    let date_fmt = xlsx_date_format();
    let mut row: u32 = 1;
    for project in &report.projects {
        for task in &project.tasks {
            tasks_sheet
                .write_string(row, 0, project.name.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 1, task.task_number.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 2, task.title.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 3, task.category.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 4, task.priority.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 5, task.status.as_str())
                .map_err(map_xlsx_error)?;
            // Progress stays a number (0–100), not a percent string.
            tasks_sheet
                .write_number(row, 6, task.progress as f64)
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 7, task.git_branch.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 8, task.commit_hash.as_str())
                .map_err(map_xlsx_error)?;
            if task.target_end_date.is_empty() {
                tasks_sheet
                    .write_blank(row, 9, &Format::new())
                    .map_err(map_xlsx_error)?;
            } else if let Some(date) = parse_date(&task.target_end_date) {
                // Real date value (serial + yyyy-mm-dd display format).
                tasks_sheet
                    .write_datetime_with_format(row, 9, date, &date_fmt)
                    .map_err(map_xlsx_error)?;
            } else {
                // Unparseable stored date: keep it as text, don't lose data.
                tasks_sheet
                    .write_string(row, 9, task.target_end_date.as_str())
                    .map_err(map_xlsx_error)?;
            }
            // Duration in MINUTES (numbers, not text — brief §5).
            tasks_sheet
                .write_number(row, 10, task.total_minutes as f64)
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 11, task.result_summary.as_str())
                .map_err(map_xlsx_error)?;
            tasks_sheet
                .write_string(row, 12, task.notes_blockers.as_str())
                .map_err(map_xlsx_error)?;
            row += 1;
        }
    }
    tasks_sheet
        .autofilter(0, 0, row.saturating_sub(1), 12)
        .map_err(map_xlsx_error)?;
    tasks_sheet.set_freeze_panes(1, 0).map_err(map_xlsx_error)?;
    for (col, width) in [
        (0, 20.0),
        (1, 10.0),
        (2, 36.0),
        (3, 14.0),
        (4, 10.0),
        (5, 13.0),
        (6, 10.0),
        (7, 16.0),
        (8, 18.0),
        (9, 12.0),
        (10, 18.0),
        (11, 40.0),
        (12, 40.0),
    ] {
        tasks_sheet
            .set_column_width(col, width)
            .map_err(map_xlsx_error)?;
    }

    // -- Sheet 3: Work Logs ------------------------------------------------
    let log_sheet = workbook.add_worksheet();
    log_sheet.set_name("Work Logs").map_err(map_xlsx_error)?;
    let log_headers = ["Date", "Task", "Project", "Description", "Minutes"];
    for (col, name) in log_headers.iter().enumerate() {
        log_sheet
            .write_string_with_format(0, col as u16, *name, &header)
            .map_err(map_xlsx_error)?;
    }
    let mut row: u32 = 1;
    for project in &report.projects {
        for task in &project.tasks {
            for log in &task.logs {
                if let Some(date) = parse_date(&log.activity_date) {
                    log_sheet
                        .write_datetime_with_format(row, 0, date, &date_fmt)
                        .map_err(map_xlsx_error)?;
                } else {
                    log_sheet
                        .write_string(row, 0, log.activity_date.as_str())
                        .map_err(map_xlsx_error)?;
                }
                log_sheet
                    .write_string(row, 1, log.task_number.as_str())
                    .map_err(map_xlsx_error)?;
                log_sheet
                    .write_string(row, 2, project.name.as_str())
                    .map_err(map_xlsx_error)?;
                log_sheet
                    .write_string(row, 3, log.description.as_str())
                    .map_err(map_xlsx_error)?;
                log_sheet
                    .write_number(row, 4, log.duration_minutes as f64)
                    .map_err(map_xlsx_error)?;
                row += 1;
            }
        }
    }
    log_sheet
        .autofilter(0, 0, row.saturating_sub(1), 4)
        .map_err(map_xlsx_error)?;
    log_sheet.set_freeze_panes(1, 0).map_err(map_xlsx_error)?;
    for (col, width) in [(0, 12.0), (1, 10.0), (2, 20.0), (3, 60.0), (4, 10.0)] {
        log_sheet
            .set_column_width(col, width)
            .map_err(map_xlsx_error)?;
    }

    // Serialize in memory — the endpoint streams the bytes; nothing is
    // written to disk (brief §7: no permanent export files).
    workbook.save_to_buffer().map_err(map_xlsx_error)
}

// ---------------------------------------------------------------------------
// PDF renderer (ADR-006: printpdf, hand-rolled pagination)
// ---------------------------------------------------------------------------

/// A4 portrait in millimetres; 10 pt body text (export layout note,
/// BACKEND_ARCHITECTURE §1).
const PAGE_W: f32 = 210.0;
const PAGE_H: f32 = 297.0;
const FONT_SIZE: f32 = 10.0;
/// Left/right margins in mm.
const MARGIN: f32 = 14.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;
/// Body region, measured from the top of the page down to the footer.
const BODY_TOP: f32 = 16.0;
const FOOTER_H: f32 = 10.0;
/// 1 pt = 1/72 inch = 0.3528 mm.
const PT: f32 = 0.3528;

/// Task-table column widths in mm (sum = CONTENT_W).
const TASK_COL_W: [f32; 5] = [
    52.0,
    30.0,
    34.0,
    20.0,
    CONTENT_W - 52.0 - 30.0 - 34.0 - 20.0,
];
/// Work-log table column widths (two columns).
const LOG_COL_W: [f32; 2] = [CONTENT_W - 24.0, 24.0];

/// Helvetica is one of the 14 base-14 fonts (never embedded), so text
/// must stay Latin-1: anything else becomes "?" — special characters
/// can't corrupt the PDF (brief §4).
fn pdf_safe(text: &str) -> String {
    text.chars()
        .map(|c| if (c as u32) <= 0xFF { c } else { '?' })
        .collect()
}

/// Greedy word-wrap. Character width ≈ 0.5 × font size (Helvetica
/// average) — a simple, dependency-free estimate good enough for tables.
fn wrap_text(text: &str, font_size: f32, width_mm: f32) -> Vec<String> {
    let char_width_mm = font_size * PT * 0.5;
    let max_chars = (width_mm / char_width_mm).max(8.0) as usize;
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        let mut current = String::new();
        for word in raw_line.split(' ') {
            if current.is_empty() {
                current = word.to_string();
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    lines
}

/// One table row: wrapped cells, never split across two pages.
struct PdfRow {
    cells: Vec<String>,
}

/// Push one line of body text at (x, y_from_top) in mm.
fn push_text_line(ops: &mut Vec<Op>, x: f32, y_from_top: f32, text: &str, size: f32, bold: bool) {
    // printpdf coordinates run from the BOTTOM of the page, so flip.
    let page_y = Mm(PAGE_H - y_from_top);
    ops.push(Op::SetTextCursor {
        pos: Point::new(Mm(x), page_y),
    });
    ops.push(Op::SetFont {
        font: if bold {
            PdfFontHandle::Builtin(BuiltinFont::HelveticaBold)
        } else {
            PdfFontHandle::Builtin(BuiltinFont::Helvetica)
        },
        size: Pt(size),
    });
    ops.push(Op::StartTextSection);
    ops.push(Op::ShowText {
        items: vec![TextItem::Text(pdf_safe(text))],
    });
    ops.push(Op::EndTextSection);
}

/// One header row of the task table (bold text on a light gray band).
/// Advances `y_from_top` past the header.
fn draw_task_header(ops: &mut Vec<Op>, y_from_top: &mut f32) {
    let header_cells = ["Task", "Cat / Pri", "Status / Prog", "Minutes", "Git ref"];
    let row_h = FONT_SIZE * PT * 1.4;
    let y0 = *y_from_top;
    let mut x = MARGIN;
    for (i, text) in header_cells.iter().enumerate() {
        let width = TASK_COL_W[i];
        // Gray background band under the header text.
        ops.push(Op::DrawRectangle {
            rectangle: printpdf::Rect {
                x: Pt((PAGE_H - (y0 + row_h)) * 72.0 / 25.4),
                y: Pt((PAGE_H - y0) * 72.0 / 25.4),
                width: Pt(width * 72.0 / 25.4),
                height: Pt(row_h * 72.0 / 25.4),
                mode: Some(PaintMode::Fill),
                winding_order: None,
            },
        });
        push_text_line(ops, x, y0, text, FONT_SIZE, true);
        x += width;
    }
    // Underline the header.
    push_rule(ops, y0 + row_h);
    *y_from_top = y0 + row_h;
}

/// One header row of the work-log table. Advances `y_from_top` past it.
fn draw_log_header(ops: &mut Vec<Op>, y_from_top: &mut f32) {
    let row_h = FONT_SIZE * PT * 1.4;
    let y0 = *y_from_top;
    let x2 = MARGIN + LOG_COL_W[0];
    // NOTE: both header cells get a band the width of the FIRST column
    // (the Minutes column is narrow; a full-width band would look odd).
    for (x, text, band_width) in [
        (MARGIN, "Date · Task · Description", LOG_COL_W[0]),
        (x2, "Minutes", 24.0),
    ] {
        ops.push(Op::DrawRectangle {
            rectangle: printpdf::Rect {
                x: Pt((PAGE_H - (y0 + row_h)) * 72.0 / 25.4),
                y: Pt((PAGE_H - y0) * 72.0 / 25.4),
                width: Pt(band_width * 72.0 / 25.4),
                height: Pt(row_h * 72.0 / 25.4),
                mode: Some(PaintMode::Fill),
                winding_order: None,
            },
        });
        push_text_line(ops, x, y0, text, FONT_SIZE, true);
    }
    push_rule(ops, y0 + row_h);
    *y_from_top = y0 + row_h;
}

/// A thin horizontal rule across the content width.
fn push_rule(ops: &mut Vec<Op>, y_from_top: f32) {
    ops.push(Op::SetOutlineThickness { pt: Pt(0.5) });
    ops.push(Op::SetOutlineColor {
        col: Color::Rgb(Rgb::new(0.0, 0.0, 0.0, None)),
    });
    ops.push(Op::DrawLine {
        line: Line {
            points: vec![
                LinePoint {
                    p: Point::new(Mm(MARGIN), Mm(PAGE_H - y_from_top)),
                    bezier: false,
                },
                LinePoint {
                    p: Point::new(Mm(PAGE_W - MARGIN), Mm(PAGE_H - y_from_top)),
                    bezier: false,
                },
            ],
            is_closed: false,
        },
    });
}

/// Draw one task row (cells wrapped; the caller guarantees the whole row
/// fits on the current page — BACKEND_ARCH §1 "no row split").
/// Advances `y_from_top` past the (possibly multi-line) row.
fn draw_task_row(ops: &mut Vec<Op>, y_from_top: &mut f32, row: &PdfRow, line_height: f32) {
    let y0 = *y_from_top;
    let rows_needed = row_line_count(row, &TASK_COL_W);
    let mut x = MARGIN;
    for (i, cell) in row.cells.iter().enumerate() {
        let width = TASK_COL_W[i];
        for (j, wrapped) in wrap_text(cell, FONT_SIZE, width).iter().enumerate() {
            push_text_line(
                ops,
                x,
                y0 + j as f32 * line_height,
                wrapped,
                FONT_SIZE,
                false,
            );
        }
        x += width;
    }
    *y_from_top = y0 + rows_needed * line_height;
}

/// Draw one work-log row (two wide columns). Advances `y_from_top`.
fn draw_log_row(ops: &mut Vec<Op>, y_from_top: &mut f32, row: &PdfRow, line_height: f32) {
    let y0 = *y_from_top;
    let rows_needed = row_line_count(row, &LOG_COL_W);
    for (i, cell) in row.cells.iter().enumerate() {
        let x = if i == 0 {
            MARGIN
        } else {
            MARGIN + LOG_COL_W[0]
        };
        let width = LOG_COL_W[i];
        for (j, wrapped) in wrap_text(cell, FONT_SIZE, width).iter().enumerate() {
            push_text_line(
                ops,
                x,
                y0 + j as f32 * line_height,
                wrapped,
                FONT_SIZE,
                false,
            );
        }
    }
    *y_from_top = y0 + rows_needed * line_height;
}

/// How many text lines a table row needs (the max over its wrapped cells).
fn row_line_count(row: &PdfRow, col_widths: &[f32]) -> f32 {
    row.cells
        .iter()
        .enumerate()
        .map(|(i, cell)| {
            let width = col_widths
                .get(i)
                .copied()
                .unwrap_or_else(|| *col_widths.last().unwrap());
            wrap_text(cell, FONT_SIZE, width).len()
        })
        .max()
        .unwrap_or(1) as f32
}

/// Build every PDF page. Rules: A4 portrait, 10 pt, table header
/// repeats on continuation pages, rows never split, page numbers in the
/// footer (export layout note + brief §4).
pub fn render_pdf(report: &ReportData) -> Result<Vec<u8>, AppError> {
    let line_height = FONT_SIZE * PT * 1.4;
    let body_bottom = PAGE_H - FOOTER_H - 6.0;

    // 1. Flatten the content into printable units. A unit is either a
    //    free-text line (title/summary) or a table row.
    enum Unit {
        Line(String, f32, bool),
        TaskRow(PdfRow),
        LogRow(PdfRow),
    }
    let mut units: Vec<Unit> = Vec::new();
    units.push(Unit::Line(
        pdf_safe("Personal SDLC Tracker — Activity Report"),
        14.0,
        true,
    ));
    // Two separate lines: "Period: from .. to" and "Generated: ts".
    units.push(Unit::Line(
        pdf_safe(&format!("Period: {}", range_label(report))),
        FONT_SIZE,
        false,
    ));
    units.push(Unit::Line(
        pdf_safe(&format!("Generated: {}", report.generated_at)),
        FONT_SIZE,
        false,
    ));
    units.push(Unit::Line(
        pdf_safe(&format!(
            "In-scope tasks: {}    Recorded work: {} ({} log entries)",
            report.total_tasks,
            format_minutes(report.total_minutes),
            report.total_logs
        )),
        FONT_SIZE,
        false,
    ));

    // Task rows, project-grouped (FR-010 order).
    let mut saw_task = false;
    for project in &report.projects {
        for task in &project.tasks {
            let git_ref = if task.git_branch.is_empty() && task.commit_hash.is_empty() {
                "—".to_string()
            } else {
                format!(
                    "{}{}",
                    task.git_branch,
                    if task.commit_hash.is_empty() {
                        String::new()
                    } else {
                        format!("@{}", task.commit_hash)
                    }
                )
            };
            units.push(Unit::TaskRow(PdfRow {
                cells: vec![
                    pdf_safe(&format!(
                        "{} · {} ({}%)",
                        task.task_number, task.title, task.progress
                    )),
                    pdf_safe(&format!(
                        "{}/{} · {} · {}",
                        task.category, task.priority, task.status, task.doc_url
                    )),
                    pdf_safe(&format!(
                        "due {} · {} min",
                        if task.target_end_date.is_empty() {
                            "—"
                        } else {
                            &task.target_end_date
                        },
                        task.total_minutes
                    )),
                    pdf_safe(&format!("{} · {}", task.task_number, task.status)),
                    pdf_safe(&git_ref),
                ],
            }));
            saw_task = true;
        }
    }
    // Work-log detail rows (activity_date ascending — FR-010).
    let mut saw_log = false;
    for project in &report.projects {
        for task in &project.tasks {
            for log in &task.logs {
                units.push(Unit::LogRow(PdfRow {
                    cells: vec![
                        pdf_safe(&format!(
                            "{} {} — {}",
                            log.activity_date, log.task_number, log.description
                        )),
                        pdf_safe(&format!("{} min", log.duration_minutes)),
                    ],
                }));
                saw_log = true;
            }
        }
    }
    if !saw_task && !saw_log {
        units.push(Unit::Line(
            "No recorded activity in this period.".into(),
            FONT_SIZE,
            false,
        ));
    }

    // 2. Paginate the units. A table row whose height would cross
    //    `body_bottom` starts a fresh page; the table header is redrawn.
    let mut pages: Vec<Vec<Op>> = Vec::new();
    let mut current: Vec<Op> = Vec::new();
    let mut y = BODY_TOP;
    // Which table (if any) owns the current page's body. A new table
    // starts on a fresh page with its header drawn; the same table
    // continues in place unless a row no longer fits (no row split).
    let mut table_section: Option<&'static str> = None;

    // Every unit is drawn on `current`. When a page would overflow (or a
    // new table must start with its header), the current page is FLUSHED
    // first and the drawing position resets to the top of a fresh page.
    // `table_section` tracks which table owns the running page so a table
    // that continues onto the next page gets its header redrawn there
    // (export layout note, BACKEND_ARCHITECTURE §1: no row split,
    // repeating headers).
    for unit in &units {
        match unit {
            Unit::Line(text, size, bold) => {
                if y + size * PT * 1.4 > body_bottom {
                    pages.push(std::mem::take(&mut current));
                    current = Vec::new();
                    y = BODY_TOP;
                }
                push_text_line(&mut current, MARGIN, y, text, *size, *bold);
                y += size * PT * 1.4;
                table_section = None; // free text breaks the table run
            }
            Unit::TaskRow(row) => {
                let height = row_line_count(row, &TASK_COL_W) * line_height;
                if y + height > body_bottom || table_section != Some("tasks") {
                    // Flush the running page (even if it only holds the
                    // title block) and start the table with its header.
                    pages.push(std::mem::take(&mut current));
                    current = Vec::new();
                    y = BODY_TOP;
                    draw_task_header(&mut current, &mut y);
                }
                draw_task_row(&mut current, &mut y, row, line_height);
                table_section = Some("tasks");
            }
            Unit::LogRow(row) => {
                let height = row_line_count(row, &LOG_COL_W) * line_height;
                if y + height > body_bottom || table_section != Some("logs") {
                    pages.push(std::mem::take(&mut current));
                    current = Vec::new();
                    y = BODY_TOP;
                    draw_log_header(&mut current, &mut y);
                }
                draw_log_row(&mut current, &mut y, row, line_height);
                table_section = Some("logs");
            }
        }
    }
    if !current.is_empty() {
        pages.push(current);
    }
    let pages = if pages.is_empty() {
        vec![Vec::new()] // even an empty report gets one page
    } else {
        pages
    };

    // 3. Assemble: footer (generated-by + page N of M) on every page.
    // NOTE: `with_pages` REPLACES the document's page list, so all pages
    // are built first and handed over in ONE call.
    let mut pdf = PdfDocument::new("Personal SDLC Tracker - Activity Report");
    let pdf_pages: Vec<PdfPage> = pages
        .iter()
        .enumerate()
        .map(|(index, page_ops)| {
            let mut ops = page_ops.clone();
            ops.push(Op::SetTextCursor {
                pos: Point::new(Mm(MARGIN), Mm(6.0)),
            });
            ops.push(Op::SetFont {
                font: PdfFontHandle::Builtin(BuiltinFont::Helvetica),
                size: Pt(8.0),
            });
            ops.push(Op::SetFillColor {
                col: Color::Rgb(Rgb::new(0.45, 0.45, 0.45, None)),
            });
            ops.push(Op::StartTextSection);
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(pdf_safe(&format!(
                    "Generated by Personal SDLC Tracker on {} - Page {} of {}",
                    report.generated_at,
                    index + 1,
                    pages.len()
                )))],
            });
            ops.push(Op::EndTextSection);
            PdfPage::new(Mm(PAGE_W), Mm(PAGE_H), ops)
        })
        .collect();
    pdf.with_pages(pdf_pages);

    let mut warnings: Vec<PdfWarnMsg> = Vec::new();
    let bytes = pdf.save(&PdfSaveOptions::default(), &mut warnings);
    if bytes.is_empty() {
        return Err(AppError::ExportFailed("pdf: empty output".into()));
    }
    Ok(bytes)
}

// ---------------------------------------------------------------------------
// Handlers (API-022…024 + the brief §7 preview endpoint)
// ---------------------------------------------------------------------------

/// Shared setup: validate the range, then load the dataset.
async fn load_report(
    app: &AppState,
    query: &ReportQuery,
) -> Result<(ReportRange, ReportData), AppError> {
    let range = resolve_report_range(query)?;
    let data = load_report_data(&app.db, &range).await?;
    Ok((range, data))
}

/// Content-Disposition filename for all three formats (API-022…024).
fn export_filename(range: &ReportRange, extension: &str) -> String {
    format!("sdlc-report_{}_{}.{}", range.from, range.to, extension)
}

/// Wrap an export payload into a download response with the right headers
/// (brief §7: correct Content-Type + Content-Disposition, safe filename).
fn export_response(
    content_type: &str,
    filename: &str,
    bytes: Vec<u8>,
) -> Result<Response, AppError> {
    let response = axum::response::Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{filename}\""),
        )
        .header(header::CONTENT_LENGTH, bytes.len().to_string())
        .body(axum::body::Body::from(bytes))
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(response)
}

/// `GET /api/reports/summary` — the preview data for the Reports page
/// (brief §8: "ringkasan dan jumlah data yang akan diekspor"). Same
/// range rules as API-022; JSON instead of a file.
pub async fn report_summary(
    State(app): State<AppState>,
    Query(query): Query<ReportQuery>,
) -> Result<Json<ReportData>, AppError> {
    let (_range, data) = load_report(&app, &query).await?;
    Ok(Json(data))
}

/// `GET /api/reports/markdown` (API-022).
pub async fn report_markdown(
    State(app): State<AppState>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, AppError> {
    let (range, data) = load_report(&app, &query).await?;
    let bytes = render_markdown(&data).into_bytes();
    export_response(
        "text/markdown; charset=utf-8",
        &export_filename(&range, "md"),
        bytes,
    )
}

/// `GET /api/reports/excel` (API-023).
pub async fn report_excel(
    State(app): State<AppState>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, AppError> {
    let (range, data) = load_report(&app, &query).await?;
    let bytes = render_xlsx(&data)?;
    export_response(
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &export_filename(&range, "xlsx"),
        bytes,
    )
}

/// `GET /api/reports/pdf` (API-024).
pub async fn report_pdf(
    State(app): State<AppState>,
    Query(query): Query<ReportQuery>,
) -> Result<Response, AppError> {
    let (range, data) = load_report(&app, &query).await?;
    let bytes = render_pdf(&data)?;
    export_response("application/pdf", &export_filename(&range, "pdf"), bytes)
}
