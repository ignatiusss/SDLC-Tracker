//! End-to-end-ish tests: build the real router on a temporary database and
//! send real HTTP requests through it (no network socket needed).
//!
//! This is the standard Axum testing pattern: `tower::ServiceExt::oneshot`
//! sends one request through the whole app — router, CORS layer, handlers —
//! exactly as a browser would, minus the TCP.

use sdlc_tracker_backend::db;
use sdlc_tracker_backend::models::{AppConfig, AppLimits, AppState};
use sdlc_tracker_backend::routes;
use tower::ServiceExt;

/// Build the app router with a throwaway database in a fresh temp dir.
///
/// `.keep()` hands back the path as an owned `PathBuf` and tells tempfile
/// not to delete the directory when the process exits. The database pool
/// must outlive the function (it lives inside the router we return), so we
/// cannot let a `TempDir` guard drop first; a few leftover test folders in
/// the OS temp directory are the standard trade-off in Rust tests.
async fn app_with_temp_database() -> axum::Router {
    let temp_dir = tempfile::tempdir().expect("temp dir").keep();
    let config = AppConfig {
        app_version: "test".into(),
        bind: "127.0.0.1:3000".into(),
        data_dir: temp_dir.to_str().unwrap().to_string(),
        db_path: temp_dir
            .join("sdlc-tracker.sqlite")
            .to_str()
            .unwrap()
            .to_string(),
        attachment_dir: temp_dir.join("attachments").to_str().unwrap().to_string(),
        limits: AppLimits {
            max_upload_mb: 25,
            max_attachments_per_task: 20,
        },
    };
    let pool = db::init_database(&config.data_dir)
        .await
        .expect("database initializes");
    let state = AppState { db: pool, config };
    routes::build_router(state)
}

/// `GET /api/health` must return 200 with the approved body shape.
#[tokio::test]
async fn health_endpoint_returns_200_and_expected_body() {
    let app = app_with_temp_database().await;

    let response = app
        .oneshot(
            axum::http::Request::builder()
                .uri("/api/health")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .expect("request completes");

    assert_eq!(response.status(), axum::http::StatusCode::OK);

    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body reads");
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("response is JSON");

    assert_eq!(body["success"], true);
    assert_eq!(body["message"], "Personal SDLC Tracker API is running");
}

/// `GET /api/config` must return 200 with the API-001 fields.
#[tokio::test]
async fn config_endpoint_returns_200_and_expected_fields() {
    let app = app_with_temp_database().await;

    let response = app
        .oneshot(
            axum::http::Request::builder()
                .uri("/api/config")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .expect("request completes");

    assert_eq!(response.status(), axum::http::StatusCode::OK);

    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body reads");
    let body: serde_json::Value = serde_json::from_slice(&bytes).expect("response is JSON");

    // Every field from docs/API_SPECIFICATION.md API-001 must be present.
    for key in [
        "app_version",
        "bind",
        "data_dir",
        "db_path",
        "attachment_dir",
        "limits",
    ] {
        assert!(body.get(key).is_some(), "missing field: {key}");
    }
    assert_eq!(body["limits"]["max_upload_mb"], 25);
    assert_eq!(body["limits"]["max_attachments_per_task"], 20);
}
