//! Route definitions: which URL + method goes to which handler, and which
//! middleware layers wrap every request.
//!
//! This is the only place that knows the full URL map (API-001 in
//! docs/API_SPECIFICATION.md; future endpoints will be added here as later
//! phases land).

use axum::http::HeaderValue;
use axum::routing::{get, put};
use axum::Router;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::handlers;
use crate::models::AppState;
use crate::reports;

/// The origins the React dev server (and `npm run preview`) may call us from.
/// Everything else is blocked — the app binds to 127.0.0.1 only, so this is
/// defense in depth, not a network boundary (docs/SECURITY_AND_RISK.md §2).
const ALLOWED_ORIGINS: [&str; 2] = ["http://localhost:5173", "http://localhost:4173"];

/// Build the complete router. `state` is moved into the router once; every
/// request handler can then read it via the `State` extractor.
pub fn build_router(state: AppState) -> Router {
    // CORS: allow the two Vite origins, the methods this API uses, no
    // credentials needed. `AllowOrigin::list` wants `HeaderValue`s, so we
    // convert each string with `from_static` (zero-copy, checked once at
    // compile time).
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(
            ALLOWED_ORIGINS
                .iter()
                .map(|origin| HeaderValue::from_static(origin)),
        ))
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([axum::http::header::CONTENT_TYPE]);

    Router::new()
        // Phase 1
        .route("/api/health", get(handlers::health))
        .route("/api/config", get(handlers::config))
        // Phase 2 — dashboard
        .route("/api/dashboard", get(handlers::dashboard))
        // Phase 2 — projects (API-003…007)
        .route(
            "/api/projects",
            get(handlers::list_projects).post(handlers::create_project),
        )
        .route(
            "/api/projects/{id}",
            get(handlers::get_project)
                .put(handlers::update_project)
                .delete(handlers::delete_project),
        )
        // Phase 2 — tasks (API-008…012)
        .route(
            "/api/tasks",
            get(handlers::list_tasks).post(handlers::create_task),
        )
        .route(
            "/api/tasks/{id}",
            get(handlers::get_task)
                .put(handlers::update_task)
                .delete(handlers::delete_task),
        )
        // Phase 2 — settings (API-025/026, theme persistence)
        .route(
            "/api/settings",
            get(handlers::get_settings).put(handlers::put_settings),
        )
        // Phase 3 — work logs (API-013…016)
        .route(
            "/api/tasks/{id}/logs",
            get(handlers::list_work_logs).post(handlers::create_work_log),
        )
        // Phase 3 — work logs (API-013…016). There is no
        // `GET /api/logs/:id` in the frozen spec — a log's detail is the
        // row itself, read from its task's list; only edit/delete exist.
        .route(
            "/api/logs/{id}",
            put(handlers::update_work_log).delete(handlers::delete_work_log),
        )
        // Phase 3 — attachments (API-017…020)
        .route(
            "/api/tasks/{id}/attachments",
            get(handlers::list_attachments).post(handlers::upload_attachment),
        )
        .route(
            "/api/attachments/{id}",
            get(handlers::download_attachment).delete(handlers::delete_attachment),
        )
        // Phase 4 — reports (API-022…024 + the brief's JSON preview)
        .route("/api/reports/markdown", get(reports::report_markdown))
        .route("/api/reports/excel", get(reports::report_excel))
        .route("/api/reports/pdf", get(reports::report_pdf))
        .route("/api/reports/summary", get(reports::report_summary))
        // Layer order: the last `.layer` runs first, so tracing wraps CORS —
        // every request gets logged, then CORS-checked.
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
