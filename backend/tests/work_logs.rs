//! Work Log tests (API-013…016): CRUD, validation, 404s, aggregation.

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

/// Seed one project + one task, return the task id.
async fn seed_task(app: &axum::Router) -> i64 {
    let (_, project) = request(app, "POST", "/api/projects", json!({ "name": "LogHost" })).await;
    let project_id = project["id"].as_i64().unwrap();
    let (_, task) = request(
        app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project_id, "title": "Seeded task" }),
    )
    .await;
    task["id"].as_i64().unwrap()
}

#[tokio::test]
async fn work_log_crud_cycle() {
    let (app, _db) = app().await;
    let task = seed_task(&app).await;

    // CREATE → 201.
    let (status, log) = request(
        &app,
        "POST",
        &format!("/api/tasks/{task}/logs"),
        json!({
            "activity_date": "2026-12-01",
            "description": "Implemented the retry queue",
            "duration_minutes": 90
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let log_id = log["id"].as_i64().unwrap();
    assert_eq!(log["task_id"], task);

    // Second log the SAME day is legal (SRS A-02: no overlap restriction).
    let (status, _) = request(
        &app,
        "POST",
        &format!("/api/tasks/{task}/logs"),
        json!({ "activity_date": "2026-12-01", "description": "Code review", "duration_minutes": 30 }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // LIST → 2 logs, total minutes visible on the task object.
    let (status, list) = request(&app, "GET", &format!("/api/tasks/{task}/logs"), json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["total"], 2);

    let (_, task_body) = request(&app, "GET", &format!("/api/tasks/{task}"), json!({})).await;
    assert_eq!(task_body["total_minutes"], 120, "FR-006 all-time sum");

    // UPDATE (fields only; task_id is not updatable).
    let (status, updated) = request(
        &app,
        "PUT",
        &format!("/api/logs/{log_id}"),
        json!({ "activity_date": "2026-12-02", "description": "edited", "duration_minutes": 120 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["duration_minutes"], 120);

    // Sending task_id → 422 (SRS FR-005 immutability).
    let (status, body) = request(
        &app,
        "PUT",
        &format!("/api/logs/{log_id}"),
        json!({ "activity_date": "2026-12-02", "description": "x", "duration_minutes": 10, "task_id": 99 }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"][0]["field"], "task_id");

    // PERIOD filter: only the 2026-12-02 log remains after the update.
    let (_, filtered) = request(
        &app,
        "GET",
        &format!("/api/tasks/{task}/logs?from=2026-12-02&to=2026-12-02"),
        json!({}),
    )
    .await;
    assert_eq!(filtered["total"], 1);

    // DELETE → 204, then 404.
    let (status, _) = request(&app, "DELETE", &format!("/api/logs/{log_id}"), json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = request(&app, "GET", &format!("/api/tasks/{task}/logs"), json!({})).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &app,
        "PUT",
        &format!("/api/logs/{log_id}"),
        json!({ "activity_date": "2026-12-02", "duration_minutes": 10 }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn work_log_validation_rules() {
    let (app, _db) = app().await;
    let task = seed_task(&app).await;
    let uri = format!("/api/tasks/{task}/logs");

    // Bad date → 422.
    let (status, body) = request(
        &app,
        "POST",
        &uri,
        json!({ "activity_date": "01/12/2026", "duration_minutes": 60 }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["details"][0]["field"], "activity_date");

    // Duration 0 and 1441 → 422; 1440 (a full day) is allowed.
    for bad in [0, 1441, -5] {
        let (status, body) = request(
            &app,
            "POST",
            &uri,
            json!({ "activity_date": "2026-12-01", "description": "d", "duration_minutes": bad }),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "duration={bad}");
        assert_eq!(body["error"]["details"][0]["field"], "duration_minutes");
    }
    let (status, _) = request(
        &app,
        "POST",
        &uri,
        json!({ "activity_date": "2026-12-01", "description": "full day", "duration_minutes": 1440 }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Future activity_date is allowed (planning).
    let (status, _) = request(
        &app,
        "POST",
        &uri,
        json!({ "activity_date": "2027-01-15", "description": "planned", "duration_minutes": 30 }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // 2001-char description → 422.
    let long = "x".repeat(2001);
    let (status, _) = request(
        &app,
        "POST",
        &uri,
        json!({ "activity_date": "2026-12-01", "description": long, "duration_minutes": 30 }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Unknown task → 404.
    let (status, _) = request(
        &app,
        "POST",
        "/api/tasks/9999/logs",
        json!({ "activity_date": "2026-12-01", "duration_minutes": 10 }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(&app, "GET", "/api/tasks/9999/logs", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn deleting_task_cascades_work_logs() {
    let (app, _db) = app().await;
    let task = seed_task(&app).await;
    request(
        &app,
        "POST",
        &format!("/api/tasks/{task}/logs"),
        json!({ "activity_date": "2026-12-01", "description": "kept log", "duration_minutes": 15 }),
    )
    .await;

    // Delete the task → its log row disappears (ON DELETE CASCADE).
    let (_, list_before) =
        request(&app, "GET", &format!("/api/tasks/{task}/logs"), json!({})).await;
    assert_eq!(list_before["total"], 1);
    let (status, _) = request(&app, "DELETE", &format!("/api/tasks/{task}"), json!({})).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    // The task list now reports the task as gone; the log query 404s.
    let (status, _) = request(&app, "GET", &format!("/api/tasks/{task}/logs"), json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
