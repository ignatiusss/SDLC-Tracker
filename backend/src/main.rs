//! Application entry point.
//!
//! Startup order (docs/SYSTEM_ARCHITECTURE.md §6):
//!   1. set up logging
//!   2. build the config (bind address, data directory, limits)
//!   3. open the SQLite database + run migrations
//!   4. build the router and serve HTTP until Ctrl+C
//!
//! All reusable logic lives in the library crate (`src/lib.rs`); this file
//! only wires things together and starts the server.

use sdlc_tracker_backend::db;
use sdlc_tracker_backend::models::{AppConfig, AppLimits, AppState};
use sdlc_tracker_backend::routes;
use std::path::Path;

/// Default port for the Phase 1 foundation (Phase 1 brief; see
/// "deviations" in the root README — the frozen docs assumed 8080).
const DEFAULT_BIND: &str = "127.0.0.1:3000";

/// Assemble the static configuration.
///
/// Default data directory = `<project root>/data`, resolved from
/// `CARGO_MANIFEST_DIR` (the folder Cargo compiles from, i.e. `backend/`)
/// so the location is IDENTICAL no matter which terminal you start the
/// app from (Phase 2 brief §3: one canonical database).
///
/// An explicit override is still possible for backup/restore workflows:
/// `SDLCT_DATA_DIR=/some/folder cargo run` (docs/DATABASE_DESIGN.md §6).
fn load_config() -> AppConfig {
    let default_data_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("CARGO_MANIFEST_DIR is backend/, which has a parent")
        .join("data")
        .to_string_lossy()
        .into_owned();
    let data_dir = std::env::var("SDLCT_DATA_DIR").unwrap_or(default_data_dir);
    let attachment_dir = format!("{data_dir}/attachments");
    AppConfig {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        bind: DEFAULT_BIND.to_string(),
        data_dir: data_dir.clone(),
        db_path: format!("{data_dir}/sdlc-tracker.sqlite"),
        attachment_dir,
        limits: AppLimits {
            max_upload_mb: 25,
            max_attachments_per_task: 20,
        },
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Logging. If the RUST_LOG environment variable is set it wins
    //    (e.g. `RUST_LOG=debug cargo run`); otherwise default to `info`.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    // 2. Config first, because the database path comes from it.
    let config = load_config();
    tracing::info!(
        bind = config.bind.as_str(),
        "starting Personal SDLC Tracker backend"
    );

    // 3. Database: create dir if missing, connect, apply migrations.
    //    `?` turns any database error into an immediate `Err` return — main
    //    then prints it and the process exits with a non-zero code.
    let pool = db::init_database(&config.data_dir).await?;

    // 3b. Phase 3: reconcile orphaned attachment files (SRS FR-007).
    //     Files without a database row are moved to orphan-quarantine/ —
    //     never deleted.
    db::reconcile_orphan_attachments(&pool, &config.attachment_dir).await;

    // 4. Build the router (state is cloned — `AppState` is cheap to clone,
    //    see models.rs) and start listening.
    let state = AppState {
        db: pool,
        config: config.clone(),
    };
    let app = routes::build_router(state);

    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!("listening on http://{}", config.bind);

    // `serve` blocks until the runtime shuts down (Ctrl+C stops `cargo run`).
    axum::serve(listener, app).await?;

    Ok(())
}
