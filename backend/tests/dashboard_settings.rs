//! Dashboard tests (API-002, SRS FR-001 calculation rules) + settings
//! tests (API-025/026, theme persistence).

mod common;
use common::app;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

async fn get(app: &axum::Router, uri: &str) -> Value {
    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn dashboard_on_empty_database_is_zeroed() {
    let (app, _db) = app().await;
    let body = get(&app, "/api/dashboard").await;

    assert_eq!(body["total_projects"], 0);
    assert_eq!(body["total_tasks"], 0);
    assert_eq!(body["overdue"], 0);
    assert_eq!(body["total_work_minutes"], 0);
    // 7-day series always has 7 entries, all zero.
    let days = body["weekly_activity"]["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    assert_eq!(days[0]["minutes"], 0);
    assert!(body["recent_tasks"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn dashboard_counts_and_overdue() {
    let (app, _db) = app().await;
    let project: i64 = {
        let request = Request::builder()
            .method("POST")
            .uri("/api/projects")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "name": "P" }).to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice::<Value>(&bytes).unwrap()["id"]
            .as_i64()
            .unwrap()
    };

    // Three tasks with different priorities/statuses; one overdue
    // (target date in the past, still open).
    let tasks = [
        json!({ "project_id": project, "title": "a", "priority": "LOW", "target_end_date": "2020-01-01" }),
        json!({ "project_id": project, "title": "b", "priority": "MEDIUM", "status": "TODO" }),
        json!({ "project_id": project, "title": "c", "priority": "CRITICAL" }),
    ];
    for task in &tasks {
        let request = Request::builder()
            .method("POST")
            .uri("/api/tasks")
            .header("content-type", "application/json")
            .body(Body::from(task.to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
    }
    let body = get(&app, "/api/dashboard").await;

    assert_eq!(body["total_projects"], 1);
    assert_eq!(body["total_tasks"], 3);
    assert_eq!(body["tasks_by_status"]["todo"], 3);
    assert_eq!(body["tasks_by_priority"]["low"], 1);
    assert_eq!(body["tasks_by_priority"]["critical"], 1);
    assert_eq!(
        body["overdue"], 1,
        "only task 'a' has a past target_end_date"
    );

    // Moving 'a' to COMPLETED removes it from overdue (A-01 rule).
    // The lifecycle requires TODO → IN_PROGRESS → COMPLETED (SRS FR-003),
    // so two updates.
    let put_status = |status: &str| {
        Request::builder()
            .method("PUT")
            .uri("/api/tasks/1")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "title": "a", "status": status, "progress": 100 }).to_string(),
            ))
            .unwrap()
    };
    let response = app
        .clone()
        .oneshot(put_status("IN_PROGRESS"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = app.clone().oneshot(put_status("COMPLETED")).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = get(&app, "/api/dashboard").await;
    assert_eq!(body["overdue"], 0);
    assert_eq!(body["completed"], 1);
    assert_eq!(body["project_overview"][0]["task_total"], 3);
}

#[tokio::test]
async fn dashboard_work_log_summary() {
    let (app, _db) = app().await;
    let project_id: i64 = {
        let request = Request::builder()
            .method("POST")
            .uri("/api/projects")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "name": "P" }).to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice::<Value>(&bytes).unwrap()["id"]
            .as_i64()
            .unwrap()
    };
    let task_id: i64 = {
        let request = Request::builder()
            .method("POST")
            .uri("/api/tasks")
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "project_id": project_id, "title": "log host" }).to_string(),
            ))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice::<Value>(&bytes).unwrap()["id"]
            .as_i64()
            .unwrap()
    };

    // Two logs on a day inside the 7-day window (today minus 2 days).
    for (description, minutes) in [
        ("Implemented the retry queue", 90),
        ("Code review of the merge", 30),
    ] {
        let date = sdlc_tracker_backend::validate::days_ago_date(2);
        let request = Request::builder()
            .method("POST")
            .uri(format!("/api/tasks/{task_id}/logs"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "activity_date": date, "description": description, "duration_minutes": minutes }).to_string(),
            ))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
    }

    let body = get(&app, "/api/dashboard").await;
    assert_eq!(body["total_work_minutes"], 120);
    // The 7-day series: day -2 carries both logs.
    let days = body["weekly_activity"]["days"].as_array().unwrap();
    let target = days
        .iter()
        .find(|day| day["date"] == sdlc_tracker_backend::validate::days_ago_date(2))
        .unwrap();
    assert_eq!(target["minutes"], 120);
    assert_eq!(target["log_count"], 2);
    // Recent activities: latest logs, newest first.
    let recent = body["recent_activities"].as_array().unwrap();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0]["description"], "Code review of the merge");
}

#[tokio::test]
async fn settings_theme_persistence_and_validation() {
    let (app, _db) = app().await;

    // Default is dark.
    assert_eq!(get(&app, "/api/settings").await["theme"], "dark");
    assert_eq!(
        get(&app, "/api/settings").await["default_report_format"],
        "pdf"
    );

    // PUT light theme → stored and readable back.
    {
        let request = Request::builder()
            .method("PUT")
            .uri("/api/settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "theme": "light" }).to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }
    assert_eq!(get(&app, "/api/settings").await["theme"], "light");

    // Invalid theme → 422, value unchanged.
    {
        let request = Request::builder()
            .method("PUT")
            .uri("/api/settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "theme": "neon" }).to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(get(&app, "/api/settings").await["theme"], "light");

    // Unknown key → 422 (closed key set, SRS FR-011).
    {
        let request = Request::builder()
            .method("PUT")
            .uri("/api/settings")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "git_commit_limit": 99 }).to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
