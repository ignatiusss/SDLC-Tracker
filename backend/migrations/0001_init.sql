-- Personal SDLC Tracker — initial schema (v1.1 baseline, docs/DATABASE_DESIGN.md)
-- v1.2 change already applied: no projects.local_repo_path, no Git settings keys.
-- Per-connection pragmas (journal_mode, foreign_keys, busy_timeout) are set in
-- src/db.rs, not here: SQLite applies them at connection time.

CREATE TABLE projects (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    name           TEXT NOT NULL COLLATE NOCASE UNIQUE,
    description    TEXT NOT NULL DEFAULT '',
    repository_url TEXT NOT NULL DEFAULT '',
    status         TEXT NOT NULL DEFAULT 'ACTIVE'
                   CHECK (status IN ('ACTIVE', 'ON_HOLD', 'ARCHIVED', 'COMPLETED')),
    created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX ix_projects_status ON projects (status);

CREATE TABLE tasks (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    task_number      TEXT NOT NULL UNIQUE,
    project_id       INTEGER NOT NULL REFERENCES projects (id) ON DELETE RESTRICT,
    title            TEXT NOT NULL,
    doc_url          TEXT NOT NULL DEFAULT '',
    git_branch       TEXT NOT NULL DEFAULT '',
    description      TEXT NOT NULL DEFAULT '',
    category         TEXT NOT NULL DEFAULT 'FEATURE'
                     CHECK (category IN ('FEATURE', 'BUG_FIX', 'ENHANCEMENT', 'MAINTENANCE', 'RESEARCH', 'DOCUMENTATION')),
    priority         TEXT NOT NULL DEFAULT 'MEDIUM'
                     CHECK (priority IN ('LOW', 'MEDIUM', 'HIGH', 'CRITICAL')),
    assigned_person  TEXT NOT NULL DEFAULT '',
    assigned_date    TEXT,
    start_date       TEXT,
    target_end_date  TEXT,
    actual_end_date  TEXT,
    status           TEXT NOT NULL DEFAULT 'TODO'
                     CHECK (status IN ('TODO', 'IN_PROGRESS', 'IN_REVIEW', 'BLOCKED', 'COMPLETED', 'CANCELLED')),
    progress         INTEGER NOT NULL DEFAULT 0 CHECK (progress BETWEEN 0 AND 100),
    commit_hash      TEXT, -- strict hex [0-9a-fA-F]{1,64}, validated by the service layer (ADR-014)
    result_summary   TEXT NOT NULL DEFAULT '',
    notes_blockers   TEXT NOT NULL DEFAULT '',
    created_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX ix_tasks_project_id ON tasks (project_id);
CREATE INDEX ix_tasks_status ON tasks (status);
CREATE INDEX ix_tasks_priority ON tasks (priority);
CREATE INDEX ix_tasks_category ON tasks (category);
CREATE INDEX ix_tasks_target_end_date ON tasks (target_end_date);
CREATE INDEX ix_tasks_created_at ON tasks (created_at);

CREATE TABLE work_logs (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id          INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    activity_date    TEXT NOT NULL,
    description      TEXT NOT NULL DEFAULT '',
    duration_minutes INTEGER NOT NULL CHECK (duration_minutes >= 1),
    created_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX ix_work_logs_task_date ON work_logs (task_id, activity_date);
CREATE INDEX ix_work_logs_activity_date ON work_logs (activity_date);

CREATE TABLE attachments (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    task_id           INTEGER NOT NULL REFERENCES tasks (id) ON DELETE CASCADE,
    filename_original TEXT NOT NULL,
    storage_key       TEXT NOT NULL UNIQUE,
    size_bytes        INTEGER NOT NULL,
    content_type      TEXT NOT NULL,
    uploaded_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX ix_attachments_task_id ON attachments (task_id);

-- Closed set of known keys (v1.2: Git keys removed); unknown keys are rejected
-- by the API layer, not by the database.
CREATE TABLE application_settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
