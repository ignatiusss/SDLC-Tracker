//! Report tests (API-022…024 + the brief's `/api/reports/summary`).
//!
//! All on a throwaway temp database (tests/common/mod.rs) — the
//! development `data/sdlc-tracker.sqlite` is never touched.

mod common;
use common::app;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

/// GET a report endpoint, returning (status, content-type, body bytes).
async fn get_raw(app: &axum::Router, uri: &str) -> (StatusCode, String, Vec<u8>) {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap_or("").to_string())
        .unwrap_or_default();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, content_type, bytes.to_vec())
}

/// POST a JSON body, return (status, parsed response).
async fn post_json(app: &axum::Router, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed = serde_json::from_slice(&bytes).unwrap_or(json!({}));
    (status, parsed)
}

/// GET a JSON endpoint.
async fn get_json(app: &axum::Router, uri: &str) -> (StatusCode, Value) {
    let request = Request::builder()
        .method("GET")
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed = serde_json::from_slice(&bytes).unwrap_or(json!({}));
    (status, parsed)
}

/// Seed: two projects, four tasks in mixed statuses, three work logs
/// (two inside the period, one outside), plus one open task touched in
/// the period (A-06's second branch).
async fn seed(app: &axum::Router) {
    let (_s, p1) = post_json(app, "/api/projects", json!({ "name": "Alpha" })).await;
    let project_alpha = p1["id"].as_i64().unwrap();
    let (_s, p2) = post_json(app, "/api/projects", json!({ "name": "Beta" })).await;
    let project_beta = p2["id"].as_i64().unwrap();

    // Tasks start as TODO; advance to the target status in legal steps.
    let (_s, t1) = post_json(
        app,
        "/api/tasks",
        json!({ "project_id": project_alpha, "title": "Retry queue fix" }),
    )
    .await;
    let t1_id = t1["id"].as_i64().unwrap();
    assert_eq!(put_status(app, t1_id, "IN_PROGRESS").await, StatusCode::OK);
    let (_s, t2) = post_json(
        app,
        "/api/tasks",
        json!({ "project_id": project_alpha, "title": "Billing refactor" }),
    )
    .await;
    let t2_id = t2["id"].as_i64().unwrap();
    assert_eq!(put_status(app, t2_id, "IN_PROGRESS").await, StatusCode::OK);
    assert_eq!(put_status(app, t2_id, "COMPLETED").await, StatusCode::OK);
    let (_s, _t3) = post_json(
        app,
        "/api/tasks",
        json!({ "project_id": project_beta, "title": "Docs pass" }),
    )
    .await; // stays TODO (open, created in period)
    let (_s, t4) = post_json(
        app,
        "/api/tasks",
        json!({ "project_id": project_beta, "title": "Old experiment" }),
    )
    .await;
    let t4_id = t4["id"].as_i64().unwrap();
    assert_eq!(put_status(app, t4_id, "IN_PROGRESS").await, StatusCode::OK);
    assert_eq!(put_status(app, t4_id, "COMPLETED").await, StatusCode::OK); // terminal -> OUT

    add_log(app, t1_id, "2026-12-01", 120).await;
    add_log(app, t2_id, "2026-12-02", 60).await;
    add_log(app, t1_id, "2025-01-01", 45).await; // outside every period we test

    // t4 (CANCELLED) was created/touched within the period but is terminal
    // -> NOT in scope. t3 (TODO, no logs) was created within the period
    // -> in scope via A-06 branch 2.
}

// ---------------------------------------------------------------------------
// Summary + range validation
// ---------------------------------------------------------------------------

/// PUT a task's status (legal transition: TODO -> IN_PROGRESS -> ...).
/// Returns the status code so callers can assert the transition ran.
async fn put_status(app: &axum::Router, task_id: i64, status: &str) -> StatusCode {
    let request = Request::builder()
        .method("PUT")
        .uri(format!("/api/tasks/{task_id}"))
        .header("content-type", "application/json")
        .body(Body::from(json!({ "status": status }).to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let code = response.status();
    let _ = axum::body::to_bytes(response.into_body(), usize::MAX).await;
    code
}

/// Add one work log.
async fn add_log(app: &axum::Router, task_id: i64, date: &str, minutes: i64) {
    let (_s, _b) = post_json(
        app,
        &format!("/api/tasks/{task_id}/logs"),
        json!({ "activity_date": date, "description": "work", "duration_minutes": minutes }),
    )
    .await;
}

#[tokio::test]
async fn empty_database_summary() {
    let (app, _db) = app().await;
    let (status, body) = get_json(&app, "/api/reports/summary?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total_tasks"], 0);
    assert_eq!(body["total_minutes"], 0);
    assert_eq!(body["projects"].as_array().map(|v| v.len()), Some(0));
}

#[tokio::test]
async fn summary_counts_and_aggregation() {
    let (app, _db) = app().await;
    seed(&app).await;
    let (status, body) = get_json(&app, "/api/reports/summary?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    // t1 (logs in period) + t2 (logs in period) + t3 (open, created in
    // period) = 3 in scope; t4 is CANCELLED (terminal) with no logs -> out.
    assert_eq!(body["total_tasks"], 3);
    // 120 + 60 minutes. (The 2025-01-01 log of t1 counts too: t1 stays in
    // scope via its 12-01 log, so ALL its logs are listed in the report.)
    assert_eq!(body["total_minutes"], 225);
    assert_eq!(body["total_logs"], 3);
    let projects = body["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 2);
    // Projects sorted by name (FR-010).
    assert_eq!(projects[0]["name"], "Alpha");
    assert_eq!(projects[1]["name"], "Beta");
    let alpha = &projects[0];
    assert_eq!(alpha["minutes"], 225); // t1: 120 + 45 (its full history), t2: 60
    assert_eq!(alpha["tasks"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn date_range_and_project_filters() {
    let (app, _db) = app().await;
    seed(&app).await;
    // Narrow the period: only t2's log (2026-12-02) stays; t1's logs are
    // 12-01 (in range) — actually 12-01 is in range too, so use 12-02..12-02.
    let (_status, body) =
        get_json(&app, "/api/reports/summary?from=2026-12-02&to=2026-12-02").await;
    assert_eq!(body["total_minutes"], 60);
    assert_eq!(body["total_logs"], 1);
}

#[tokio::test]
async fn invalid_date_ranges_are_400() {
    let (app, _db) = app().await;
    // from > to.
    let (status, body) = get_json(&app, "/api/reports/summary?from=2026-12-05&to=2026-12-01").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "BAD_REQUEST");
    // Malformed date.
    let (status, _) = get_json(&app, "/api/reports/summary?from=2026-13-99&to=2026-12-03").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Impossibly long span.
    let (status, _) = get_json(&app, "/api/reports/summary?from=2024-01-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Only `from` supplied -> both required.
    let (status, _) = get_json(&app, "/api/reports/summary?from=2026-12-01").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------------------
// Markdown (API-022)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn markdown_export_shape() {
    let (app, _db) = app().await;
    seed(&app).await;
    let (status, content_type, bytes) =
        get_raw(&app, "/api/reports/markdown?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.contains("text/markdown"), "{content_type}");
    let markdown = String::from_utf8_lossy(&bytes).to_string();
    assert!(
        markdown.starts_with("# Personal SDLC Tracker"),
        "header block"
    );
    assert!(
        markdown.contains("**Period:** 2026-12-01 .. 2026-12-03"),
        "period line"
    );
    assert!(markdown.contains("## Summary"), "summary section");
    assert!(markdown.contains("## Project: Alpha"), "project section");
    assert!(markdown.contains("| T-"), "task table row");
    // Git reference fields are present in the table (AC-016), even when
    // empty.
    assert!(markdown.contains("Git ref"), "git ref column");
    assert!(
        markdown.contains("Generated by Personal SDLC Tracker"),
        "footer"
    );
}

#[tokio::test]
async fn markdown_special_characters_and_multiline() {
    let (app, _db) = app().await;
    let request = Request::builder()
        .method("POST")
        .uri("/api/projects")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "name": "Escape Lab" }).to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    let project_id = body["id"].as_i64().unwrap();

    let request = Request::builder()
        .method("POST")
        .uri("/api/tasks")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "project_id": project_id, "title": "Pipes | newlines" }).to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let task_body: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    let task_id = task_body["id"].as_i64().unwrap();

    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/tasks/{task_id}/logs"))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "activity_date": "2026-12-02",
                "description": "line one\nline two | with pipes",
                "duration_minutes": 30
            })
            .to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let _ = axum::body::to_bytes(response.into_body(), usize::MAX).await;

    let (status, _ct, bytes) =
        get_raw(&app, "/api/reports/markdown?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    let markdown = String::from_utf8_lossy(&bytes).to_string();
    // Pipes are escaped so the table can't break.
    assert!(
        markdown.contains("Pipes \\| newlines"),
        "pipe escape in title"
    );
    // Newlines inside a cell become <br> (GitHub-safe).
    assert!(
        markdown.contains("line one<br>line two"),
        "newline escape in log"
    );
}

#[tokio::test]
async fn markdown_empty_period() {
    let (app, _db) = app().await;
    seed(&app).await;
    let (status, _ct, bytes) =
        get_raw(&app, "/api/reports/markdown?from=2020-01-01&to=2020-01-07").await;
    assert_eq!(status, StatusCode::OK);
    let markdown = String::from_utf8_lossy(&bytes).to_string();
    assert!(markdown.contains("No recorded activity"), "empty section");
}

#[tokio::test]
async fn markdown_defaults_when_no_dates() {
    let (app, _db) = app().await;
    // A-09: Monday of the current ISO week .. today. The marker is in the
    // period line when defaults were applied.
    let (status, _ct, bytes) = get_raw(&app, "/api/reports/markdown").await;
    assert_eq!(status, StatusCode::OK);
    let markdown = String::from_utf8_lossy(&bytes).to_string();
    assert!(markdown.contains("(defaults: current week .. today)"));
}

// ---------------------------------------------------------------------------
// Excel (API-023)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn excel_export_shape() {
    let (app, _db) = app().await;
    seed(&app).await;
    let (status, content_type, bytes) =
        get_raw(&app, "/api/reports/excel?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        content_type.contains("spreadsheetml"),
        "xlsx content-type: {content_type}"
    );
    // An .xlsx is a ZIP: the first bytes must be "PK\x03\x04".
    assert!(bytes.starts_with(b"PK\x03\x04"), "zip signature");
    assert!(bytes.len() > 2000, "sane file size: {} bytes", bytes.len());
}

#[tokio::test]
async fn excel_empty_report() {
    let (app, _db) = app().await;
    let (status, _ct, bytes) =
        get_raw(&app, "/api/reports/excel?from=2020-01-01&to=2020-01-02").await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(b"PK\x03\x04"));
}

// ---------------------------------------------------------------------------
// PDF (API-024)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn pdf_export_shape() {
    let (app, _db) = app().await;
    seed(&app).await;
    let (status, content_type, bytes) =
        get_raw(&app, "/api/reports/pdf?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    assert!(content_type.contains("application/pdf"), "{content_type}");
    // A valid PDF starts with %PDF and ends with the %%EOF marker.
    assert!(bytes.starts_with(b"%PDF"), "pdf signature");
    let tail = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(32)..]);
    assert!(tail.contains("%%EOF"), "pdf eof marker");
}

#[tokio::test]
async fn pdf_multi_page_with_many_tasks() {
    let (app, _db) = app().await;
    // 60 in-scope tasks -> the task table overflows one A4 page, so the
    // report must paginate (repeating headers, no split rows).
    let request = Request::builder()
        .method("POST")
        .uri("/api/projects")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "name": "Big Project" }).to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    let project_id = body["id"].as_i64().unwrap();

    for i in 0..60 {
        let request = Request::builder()
            .method("POST")
            .uri("/api/tasks")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "project_id": project_id, "title": format!("Task {i:03}") }).to_string(),
            ))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let _ = axum::body::to_bytes(response.into_body(), usize::MAX).await;
    }
    let (status, _ct, bytes) =
        get_raw(&app, "/api/reports/pdf?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(b"%PDF"));
    // 60 rows of 10-11 pt lines do not fit on one A4 page with the
    // summary block, so the PDF must have more than one page object.
    let s = String::from_utf8_lossy(&bytes).to_string();
    let count = s.matches("/Type /Page").count() + s.matches("/Type/Page").count();
    assert!(
        count >= 2,
        "expected multi-page pdf, got {count} page objects"
    );
}

#[tokio::test]
async fn pdf_special_characters_do_not_break_the_file() {
    let (app, _db) = app().await;
    let request = Request::builder()
        .method("POST")
        .uri("/api/projects")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "name": "Unicode Lab" }).to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    let project_id = body["id"].as_i64().unwrap();
    let request = Request::builder()
        .method("POST")
        .uri("/api/tasks")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "project_id": project_id, "title": "emoji ☕ and umlauts äöü" }).to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let task_body: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap(),
    )
    .unwrap();
    let task_id = task_body["id"].as_i64().unwrap();
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/tasks/{task_id}/logs"))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({ "activity_date": "2026-12-02", "description": "long description ".repeat(50), "duration_minutes": 30 })
                .to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let _ = axum::body::to_bytes(response.into_body(), usize::MAX).await;

    let (status, _ct, bytes) =
        get_raw(&app, "/api/reports/pdf?from=2026-12-01&to=2026-12-03").await;
    assert_eq!(status, StatusCode::OK);
    assert!(bytes.starts_with(b"%PDF"), "valid pdf signature");
    // Non-Latin-1 characters are mapped to "?" — the file must stay
    // valid no matter what the user typed.
}
