//! Tasks CRUD tests (API-008…012): lifecycle, validation, Git reference
//! rules (strict hex commit hash), relations, deletion.

mod common;
use common::app;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn request(app: &axum::Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(json!({}))
    };
    (status, parsed)
}

/// Seed one project, return its id.
async fn seed_project(app: &axum::Router) -> i64 {
    let (_, body) = request(
        app,
        "POST",
        "/api/projects",
        json!({ "name": "Seeded", "status": "ACTIVE" }),
    )
    .await;
    body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn task_crud_full_cycle() {
    let (app, _db) = app().await;
    let project = seed_project(&app).await;

    // CREATE (blank task_number → auto T-0001).
    let (status, body) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({
            "project_id": project,
            "title": "Implement login",
            "category": "FEATURE",
            "priority": "HIGH",
            "git_branch": "feature/login",
            "commit_hash": "9f2c1ab",
            "start_date": "2026-12-01",
            "target_end_date": "2026-12-31"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["task_number"], "T-0001");
    assert_eq!(body["status"], "TODO");
    assert_eq!(body["commit_hash"], "9f2c1ab");
    assert_eq!(body["total_minutes"], 0);
    let task_id = body["id"].as_i64().unwrap();

    // Auto sequence continues.
    let (_, body2) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "Second task" }),
    )
    .await;
    assert_eq!(body2["task_number"], "T-0002");

    // UPDATE: legal transition TODO → IN_PROGRESS.
    let (status, body) = request(
        &app,
        "PUT",
        &format!("/api/tasks/{task_id}"),
        json!({
            "title": "Implement login", "category": "FEATURE", "priority": "HIGH",
            "status": "IN_PROGRESS", "progress": 40
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "IN_PROGRESS");

    // Illegal transition IN_PROGRESS → TODO → 409 INVALID_TRANSITION.
    let (status, body) = request(
        &app,
        "PUT",
        &format!("/api/tasks/{task_id}"),
        json!({ "title": "x", "status": "TODO" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "INVALID_TRANSITION");

    // COMPLETED auto-rules: progress forced 100, actual_end_date filled.
    let (_, body) = request(
        &app,
        "PUT",
        &format!("/api/tasks/{task_id}"),
        json!({ "title": "done", "status": "COMPLETED", "progress": 5 }),
    )
    .await;
    assert_eq!(body["progress"], 100);
    assert!(body["actual_end_date"].as_str().unwrap().len() == 10);

    // DELETE → 204, then 404.
    let (status, _) = request(&app, "DELETE", &format!("/api/tasks/{task_id}"), json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = request(&app, "GET", &format!("/api/tasks/{task_id}"), json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn task_validation_rules() {
    let (app, _db) = app().await;
    let project = seed_project(&app).await;

    // Non-TODO initial status → 422.
    let (status, _) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "t", "status": "IN_PROGRESS" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Non-hex commit hash → 422 (OQ-017 strict hex).
    for bad in ["xyz123", "abc-123", "commit123"] {
        let (status, body) = request(
            &app,
            "POST",
            "/api/tasks",
            json!({ "project_id": project, "title": "t", "commit_hash": bad }),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "commit_hash={bad}"
        );
        assert_eq!(body["error"]["details"][0]["field"], "commit_hash");
    }
    // 65-char hash → 422.
    let too_long = "a".repeat(65);
    let (status, _) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "t", "commit_hash": too_long }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Whitespace-padded hash is trimmed and accepted.
    let (status, body) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "t", "commit_hash": "  A1B2  " }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["commit_hash"], "A1B2");

    // Branch with illegal characters → 422.
    let (status, _) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "t", "git_branch": "main (wip)" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Invalid date → 422; progress > 100 → 422; bad doc_url → 422.
    for body in [
        json!({ "project_id": project, "title": "t", "start_date": "01/12/2026" }),
        json!({ "project_id": project, "title": "t", "progress": 150 }),
        json!({ "project_id": project, "title": "t", "doc_url": "javascript:alert(1)" }),
    ] {
        let (status, _) = request(&app, "POST", "/api/tasks", body).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    // Unknown project → 404.
    let (status, _) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": 99999, "title": "t" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Duplicate explicit task number → 409.
    request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "t", "task_number": "CUSTOM-1" }),
    )
    .await;
    let (status, _) = request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "t2", "task_number": "CUSTOM-1" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn project_delete_blocked_while_tasks_exist() {
    let (app, _db) = app().await;
    let project = seed_project(&app).await;
    request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "kept" }),
    )
    .await;

    // DELETE project with a task → 409 PROJECT_HAS_TASKS (A-03).
    let (status, body) = request(
        &app,
        "DELETE",
        &format!("/api/projects/{project}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "PROJECT_HAS_TASKS");

    // After deleting the task, the project can go.
    let task_id: i64 = {
        let (_, list) = request(&app, "GET", "/api/tasks", json!({})).await;
        list["items"][0]["id"].as_i64().unwrap()
    };
    request(&app, "DELETE", &format!("/api/tasks/{task_id}"), json!({})).await;
    let (status, _) = request(
        &app,
        "DELETE",
        &format!("/api/projects/{project}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn task_list_filters_and_sort() {
    let (app, _db) = app().await;
    let project = seed_project(&app).await;
    request(
        &app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project, "title": "Alpha login", "priority": "HIGH", "status": "TODO" }),
    )
    .await;
    let task_id: i64 = {
        let (_, list) = request(&app, "GET", "/api/tasks", json!({})).await;
        list["items"][0]["id"].as_i64().unwrap()
    };
    request(
        &app,
        "PUT",
        &format!("/api/tasks/{task_id}"),
        json!({ "title": "Alpha login", "status": "IN_PROGRESS", "priority": "HIGH" }),
    )
    .await;

    // Status filter.
    let (_, body) = request(&app, "GET", "/api/tasks?status=IN_PROGRESS", json!({})).await;
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["title"], "Alpha login");

    // Search (case-insensitive on title).
    let (_, body) = request(&app, "GET", "/api/tasks?search=alpha", json!({})).await;
    assert_eq!(body["total"], 1);

    // Project filter.
    let (_, body) = request(
        &app,
        "GET",
        &format!("/api/tasks?project_id={project}"),
        json!({}),
    )
    .await;
    assert_eq!(body["total"], 1);

    // Priority filter.
    let (_, body) = request(&app, "GET", "/api/tasks?priority=HIGH", json!({})).await;
    assert_eq!(body["total"], 1);
}
