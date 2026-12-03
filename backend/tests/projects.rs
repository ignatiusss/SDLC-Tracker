//! Projects CRUD tests (API-003…007) against a temporary database.

mod common;
use common::app;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use tower::ServiceExt;

/// Helper: send a JSON request, return (status, parsed body).
async fn send(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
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

#[tokio::test]
async fn project_crud_full_cycle() {
    let (app, _db) = app().await;

    // CREATE → 201 with the row.
    let (status, body) = send(
        &app,
        "POST",
        "/api/projects",
        json!({ "name": "Billing", "description": "billing service", "status": "ACTIVE" }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["name"], "Billing");
    assert_eq!(body["status"], "ACTIVE");
    let project_id = body["id"].as_i64().unwrap();

    // LIST → present, and search finds it case-insensitively.
    let (status, body) = send(&app, "GET", "/api/projects?search=billi", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["name"], "Billing");

    // GET by id.
    let (status, body) = send(
        &app,
        "GET",
        &format!("/api/projects/{project_id}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["description"], "billing service");

    // UPDATE.
    let (status, body) = send(
        &app,
        "PUT",
        &format!("/api/projects/{project_id}"),
        json!({ "name": "Billing V2", "description": "renamed", "repository_url": "https://git.example.com/billing", "status": "ON_HOLD" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Billing V2");
    assert_eq!(body["status"], "ON_HOLD");

    // DELETE → 204, then 404.
    let (status, _) = send(
        &app,
        "DELETE",
        &format!("/api/projects/{project_id}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send(
        &app,
        "GET",
        &format!("/api/projects/{project_id}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn project_validation_and_conflicts() {
    let (app, _db) = app().await;

    // Empty name → 422 with field details.
    let (status, body) = send(&app, "POST", "/api/projects", json!({ "name": "  " })).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert!(!body["error"]["details"].as_array().unwrap().is_empty());

    // Bad repository URL scheme → 422.
    let (status, _) = send(
        &app,
        "POST",
        "/api/projects",
        json!({ "name": "X", "repository_url": "ftp://nope" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Unknown status → 422.
    let (status, _) = send(
        &app,
        "POST",
        "/api/projects",
        json!({ "name": "X", "status": "BOGUS" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Duplicate name (case-insensitive) → 409 CONFLICT.
    send(&app, "POST", "/api/projects", json!({ "name": "Billing" })).await;
    let (status, body) = send(&app, "POST", "/api/projects", json!({ "name": "billing" })).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "CONFLICT");

    // Unknown id → 404 with the standard envelope.
    let (status, body) = send(&app, "GET", "/api/projects/999", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}
