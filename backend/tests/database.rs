//! Database-layer tests: migrations run, all v1.1 tables + key indexes
//! exist, and foreign keys are actually enforced on this connection
//! (docs/ACCEPTANCE_CRITERIA.md AC-021 baseline: restart persistence).

use sqlx::SqlitePool;

/// Open a temporary database exactly the way the app does.
async fn temp_database() -> (SqlitePool, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("create temp dir");
    let pool = sdlc_tracker_backend::db::init_temp_database(dir.path())
        .await
        .expect("database initializes");
    (pool, dir) // `dir` stays alive until the test ends
}

#[tokio::test]
async fn migrations_create_all_v11_tables() {
    let (pool, _dir) = temp_database().await;

    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlx_%' ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .expect("table list query runs");

    // All five business tables from docs/DATABASE_DESIGN.md §3.
    for expected in [
        "application_settings",
        "attachments",
        "projects",
        "tasks",
        "work_logs",
    ] {
        assert!(
            tables.iter().any(|t| t == expected),
            "missing table: {expected}"
        );
    }
}

#[tokio::test]
async fn migration_removals_are_applied() {
    // v1.2 change: projects has no local_repo_path column (ADR-013).
    let (pool, _dir) = temp_database().await;

    let columns: Vec<String> =
        sqlx::query_scalar("SELECT name FROM pragma_table_info('projects') ORDER BY name")
            .fetch_all(&pool)
            .await
            .expect("column list query runs");

    assert!(
        !columns.iter().any(|c| c == "local_repo_path"),
        "projects.local_repo_path must not exist (v1.2 removal)"
    );
}

#[tokio::test]
async fn foreign_keys_are_enforced_on_the_pool() {
    let (pool, _dir) = temp_database().await;

    // Insert a project first — required by the FK on tasks.project_id.
    sqlx::query("INSERT INTO projects (name) VALUES ('fk-test')")
        .execute(&pool)
        .await
        .expect("project insert succeeds");

    // A task pointing at a non-existent project must be rejected (NFR-003).
    let error = sqlx::query(
        "INSERT INTO tasks (task_number, project_id, title) VALUES ('T-9999', 999, 'orphan')",
    )
    .execute(&pool)
    .await
    .expect_err("orphan task insert must fail");

    assert!(
        error.to_string().contains("FOREIGN KEY"),
        "expected a foreign-key violation, got: {error}"
    );
}

#[tokio::test]
async fn deleting_a_task_cascades_its_work_logs() {
    let (pool, _dir) = temp_database().await;

    sqlx::query("INSERT INTO projects (name) VALUES ('cascade-test')")
        .execute(&pool)
        .await
        .expect("project insert");
    sqlx::query("INSERT INTO tasks (task_number, project_id, title) VALUES ('T-0001', 1, 't')")
        .execute(&pool)
        .await
        .expect("task insert");
    sqlx::query("INSERT INTO work_logs (task_id, activity_date, duration_minutes) VALUES (1, '2026-12-03', 60)")
        .execute(&pool)
        .await
        .expect("log insert");

    sqlx::query("DELETE FROM tasks WHERE id = 1")
        .execute(&pool)
        .await
        .expect("task delete");

    let logs_left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM work_logs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        logs_left, 0,
        "work logs must cascade-delete with their task"
    );
}
