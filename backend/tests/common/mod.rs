//! Shared helpers for the integration tests: build the real router on a
//! throwaway database (same app code as production, no network socket).

use sdlc_tracker_backend::models::{AppConfig, AppLimits, AppState};
use sdlc_tracker_backend::routes;
use std::sync::Arc;

/// Build the router with a temp-dir database and the production limits
/// (25 MB upload, 20 attachments per task).
///
/// Returns `(router, guard)`: the `Arc<TempDir>` keeps the database file
/// alive for the whole test (all `oneshot` calls share one router, which
/// shares one pool, which points at this file).
pub async fn app() -> (axum::Router, Arc<tempfile::TempDir>) {
    app_with_limits(25, 20).await
}

/// Same, but with custom upload/attachment limits (tests the 413 path
/// with a small 1 MB cap instead of a 25 MB test body).
pub async fn app_with_limits(
    max_upload_mb: u32,
    max_attachments_per_task: u32,
) -> (axum::Router, Arc<tempfile::TempDir>) {
    let dir = Arc::new(tempfile::tempdir().expect("temp dir"));
    let config = AppConfig {
        app_version: "test".into(),
        bind: "127.0.0.1:3000".into(),
        data_dir: dir.path().to_str().unwrap().to_string(),
        db_path: dir
            .path()
            .join("sdlc-tracker.sqlite")
            .to_str()
            .unwrap()
            .to_string(),
        attachment_dir: dir.path().join("attachments").to_str().unwrap().to_string(),
        limits: AppLimits {
            max_upload_mb,
            max_attachments_per_task,
        },
    };
    let pool = sdlc_tracker_backend::db::init_database(&config.data_dir)
        .await
        .expect("database initializes");
    let state = AppState { db: pool, config };
    (routes::build_router(state), dir)
}
