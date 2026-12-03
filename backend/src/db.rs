//! SQLite connection, pragmas, and migrations.
//!
//! One function to call from `main.rs`: `init_database(data_dir)`.
//! It does three things, in order:
//! 1. Make sure the data directory exists (create if missing).
//! 2. Open a SQLx connection pool with all SQLite settings configured.
//! 3. Run every migration in `migrations/` that has not run yet.

use sqlx::migrate::Migrator;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::SqlitePool;
use std::path::Path;
use std::time::Duration;

/// Open the database and apply pending migrations.
///
/// `data_dir` is where `sdlc-tracker.sqlite` lives. The directory is created
/// if missing, so the very first start of a fresh checkout just works.
///
/// Errors are returned with `Result`/`?` instead of panicking: `main.rs`
/// prints them and exits, which keeps the failure obvious while developing.
pub async fn init_database(data_dir: &str) -> Result<SqlitePool, sqlx::Error> {
    // 1. `create_dir_all` is a no-op when the path already exists, so this
    //    is safe on every restart.
    std::fs::create_dir_all(data_dir)?;

    // 2. All SQLite behavior is configured on the connection options, so it
    //    applies to every connection the pool opens (docs/DATABASE_DESIGN.md
    //    §1 "Pragmas on open"):
    //    - `.filename`            where the database file lives
    //    - `.create_if_missing`   create the file on first start
    //    - `.foreign_keys(true)`  enforce FOREIGN KEY constraints (FR-012)
    //    - `.journal_mode(Wal)`   write-ahead logging: readers never block
    //                              the writer; a clean start replays any
    //                              unfinished work (NFR-014). Persists in
    //                              the file.
    //    - `.busy_timeout(5s)`    wait up to 5 s on a locked DB instead of
    //                              failing instantly (E-12).
    let db_path = format!("{data_dir}/sdlc-tracker.sqlite");
    // `&db_path` (a reference) instead of moving the String in: SQLite only
    // needs the path while it opens the connection, and we still use the
    // string for the log line at the end of this function.
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));

    // A pool of exactly 1 connection: SQLite allows one writer at a time
    // (NFR-003 single-writer model), and this app is a single local user.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;

    // 3. Run the migrations. The folder is resolved from
    //    `CARGO_MANIFEST_DIR` (compile-time: `backend/`) so migrations are
    //    found no matter which directory the app is started from. `run`
    //    applies every migration that has not run yet, in file order, and
    //    records applied versions in the internal `_sqlx_migrations`
    //    table. Restarting the app never re-applies an old migration.
    //    `.map_err` converts a "folder not found" into a clear
    //    configuration error instead of an opaque io failure.
    let migrations_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let migrator = Migrator::new(migrations_dir.as_path())
        .await
        .map_err(|error| sqlx::Error::Configuration(Box::new(error)))?;
    migrator.run(&pool).await?;

    tracing::info!("database ready at {db_path} (migrations applied)");
    Ok(pool)
}

/// Test helper: build a pool on a temporary directory using the exact same
/// setup as `init_database`. Used by the `tests/` suite.
pub async fn init_temp_database(directory: &Path) -> Result<SqlitePool, sqlx::Error> {
    init_database(directory.to_str().expect("temp dir path is valid UTF-8")).await
}

/// Phase 3 startup reconciliation (SRS FR-007): any file inside the
/// attachments directory that has no matching row is moved to
/// `orphan-quarantine/` (never deleted — data is never silently dropped).
///
/// Called from `main.rs` right after `init_database`: it is a read-the-DB,
/// walk-the-disk, move-the-leftovers pass. A few `tracing::info!` lines
/// is all the output; failures are logged, not fatal.
pub async fn reconcile_orphan_attachments(pool: &SqlitePool, attachment_dir: &str) {
    // Everything the database knows about, as a set of `storage_key`s.
    let known_keys: Vec<String> = sqlx::query_scalar("SELECT storage_key FROM attachments")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let known: std::collections::HashSet<String> = known_keys.into_iter().collect();

    // Walk `<task_id>/<file>` two levels deep (the layout this app writes).
    let base = std::path::Path::new(attachment_dir);
    let entries = match std::fs::read_dir(base) {
        Ok(entries) => entries,
        // The directory may not exist yet (no uploads ever) — nothing to do.
        Err(_) => return,
    };
    let quarantined = std::path::Path::new(attachment_dir).join("orphan-quarantine");
    for entry in entries.flatten() {
        let task_dir = entry.path();
        if !task_dir.is_dir() {
            continue;
        }
        // Skip the quarantine folder itself (it holds already-processed orphans).
        if task_dir.file_name().and_then(|name| name.to_str()) == Some("orphan-quarantine") {
            continue;
        }
        let inner = match std::fs::read_dir(&task_dir) {
            Ok(inner) => inner,
            Err(_) => continue,
        };
        for file in inner.flatten() {
            // `DirEntry::file_name` returns an `OsString` (never Option).
            let name = file.file_name();
            let Some(file_name) = name.to_str() else {
                continue;
            };
            let storage_key = format!(
                "{}/{}",
                task_dir
                    .file_name()
                    .unwrap_or_default()
                    .to_str()
                    .unwrap_or_default(),
                file_name
            );
            if known.contains(&storage_key) {
                continue; // a database row owns this file
            }
            // No row → quarantined (renamed with a timestamp suffix so two
            // orphans with the same name can't collide).
            let destination = quarantined.join(file_name);
            if let Err(error) = std::fs::create_dir_all(&quarantined).and_then(|_| {
                std::fs::rename(
                    file.path(),
                    destination.with_file_name(format!(
                        "{}-{}",
                        file_name,
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|duration| duration.as_secs())
                            .unwrap_or(0)
                    )),
                )
            }) {
                tracing::warn!(storage_key = %storage_key, "orphan quarantine move failed: {error}");
            } else {
                tracing::info!(storage_key = %storage_key, "moved orphan attachment file to quarantine");
            }
        }
    }
}
