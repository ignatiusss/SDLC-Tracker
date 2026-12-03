# Database Design — Personal SDLC Tracker

**Purpose:** SQLite schema, relationships, integrity rules, migration and backup strategy.
**Related:** `SRS.md` FR-002…FR-012, `API_SPECIFICATION.md`, `SECURITY_AND_RISK.md`.

## 1. Conventions

| Convention | Rule |
|---|---|
| Timestamps | `TEXT` ISO-8601 UTC, `YYYY-MM-DDTHH:MM:SSZ` (second precision, no sub-seconds needed) |
| Dates | `TEXT` `YYYY-MM-DD`, calendar semantics, no timezone |
| IDs | `INTEGER PRIMARY KEY` (rowid alias), autoincrement |
| FKs | enforced (`PRAGMA foreign_keys=ON` every connection); `ON DELETE` explicit per edge |
| Text limits | enforced at service layer (DB stores `TEXT`); sizes in `SRS.md` FR tables |
| Pragmas on open | `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout=5000` |
| Enum values | stored as upper-case `TEXT` with `CHECK` constraints |

## 2. ERD

```mermaid
erDiagram
  projects ||--o{ tasks : "1:N"
  tasks ||--o{ work_logs : "1:N CASCADE"
  tasks ||--o{ attachments : "1:N CASCADE"
  application_settings { }
  projects {
    INTEGER id PK
    TEXT name "UNIQUE, 1-120"
    TEXT description
    TEXT repository_url
    TEXT status "ACTIVE|ON_HOLD|ARCHIVED|COMPLETED"
    TEXT created_at
    TEXT updated_at
  }
  tasks {
    INTEGER id PK
    TEXT task_number "UNIQUE"
    INTEGER project_id FK
    TEXT title
    TEXT doc_url
    TEXT git_branch
    TEXT description
    TEXT category "FEATURE|BUG_FIX|ENHANCEMENT|MAINTENANCE|RESEARCH|DOCUMENTATION"
    TEXT priority "LOW|MEDIUM|HIGH|CRITICAL"
    TEXT assigned_person
    TEXT assigned_date
    TEXT start_date
    TEXT target_end_date
    TEXT actual_end_date
    TEXT status "TODO|IN_PROGRESS|IN_REVIEW|BLOCKED|COMPLETED|CANCELLED"
    INTEGER progress "0-100"
    TEXT commit_hash
    TEXT result_summary
    TEXT notes_blockers
    TEXT created_at
    TEXT updated_at
  }
  work_logs {
    INTEGER id PK
    INTEGER task_id FK "CASCADE"
    TEXT activity_date
    TEXT description
    INTEGER duration_minutes ">= 1"
    TEXT created_at
    TEXT updated_at
  }
  attachments {
    INTEGER id PK
    INTEGER task_id FK "CASCADE"
    TEXT filename_original
    TEXT storage_key "UNIQUE: <task_id>/<uuid><ext>"
    INTEGER size_bytes
    TEXT content_type
    TEXT uploaded_at
  }
  application_settings {
    TEXT key PK
    TEXT value "JSON scalar"
    TEXT updated_at
  }
```

## 3. Tables (DB-xxx requirements)

### DB-001 `projects`

| Column | Type | PK/FK | Null | Default | Notes |
|---|---|---|---|---|---|
| id | INTEGER | PK | no | autoincrement | |
| name | TEXT | | no | — | UNIQUE (case-insensitive via `COLLATE NOCASE`), 1–120 chars (service) |
| description | TEXT | | no | `''` | ≤ 2000 |
| repository_url | TEXT | | no | `''` | `http(s)://` or `git@` form (plain link, never fetched) |
| status | TEXT | | no | `'ACTIVE'` | CHECK in 4 values |
| created_at | TEXT | | no | `strftime('%Y-%m-%dT%H:%M:%SZ','now')` | UTC |
| updated_at | TEXT | | no | same | service-updated |

Index: `ix_projects_name` (UNIQUE), `ix_projects_status`.

### DB-002 `tasks`

| Column | Type | PK/FK | Null | Default | Notes |
|---|---|---|---|---|---|
| id | INTEGER | PK | no | autoincrement | |
| task_number | TEXT | | no | service-generated `T-NNNN` | UNIQUE; 1–64 chars |
| project_id | INTEGER | FK→projects.id | no | — | `ON DELETE RESTRICT` (A-03) |
| title | TEXT | | no | — | 1–200 |
| doc_url | TEXT | | no | `''` | `http(s)` only, empty allowed |
| git_branch | TEXT | | no | `''` | pattern `[A-Za-z0-9/._-]` |
| description | TEXT | | no | `''` | ≤ 20 000 |
| category | TEXT | | no | `'FEATURE'` | CHECK in 6 values |
| priority | TEXT | | no | `'MEDIUM'` | CHECK in 4 values |
| assigned_person | TEXT | | no | `''` | |
| assigned_date | TEXT | | yes | NULL | `YYYY-MM-DD` |
| start_date | TEXT | | yes | NULL | |
| target_end_date | TEXT | | yes | NULL | overdue rule input (A-01) |
| actual_end_date | TEXT | | yes | NULL | auto-filled on COMPLETED (A-05) |
| status | TEXT | | no | `'TODO'` | CHECK in 6 values |
| progress | INTEGER | | no | `0` | 0–100, CHECK |
| commit_hash | TEXT | | yes | NULL | manual reference; strict hex `[0-9a-fA-F]{1,64}` after trimming (OQ-017 resolved — service-validated, no DB CHECK) |
| result_summary | TEXT | | no | `''` | |
| notes_blockers | TEXT | | no | `''` | |
| created_at / updated_at | TEXT | | no | UTC now / same | |

Indexes: `ix_tasks_project_id`, `ix_tasks_status`, `ix_tasks_priority`, `ix_tasks_category`, `ix_tasks_target_end_date`, `ix_tasks_created_at`, UNIQUE `ix_tasks_task_number`.

### DB-003 `work_logs`

| Column | Type | PK/FK | Null | Default | Notes |
|---|---|---|---|---|---|
| id | INTEGER | PK | no | autoincrement | |
| task_id | INTEGER | FK→tasks.id | no | — | `ON DELETE CASCADE` |
| activity_date | TEXT | | no | — | `YYYY-MM-DD` |
| description | TEXT | | no | `''` | ≤ 2000 |
| duration_minutes | INTEGER | | no | — | CHECK `>= 1` (cap 1440 at service) |
| created_at / updated_at | TEXT | | no | UTC now | |

Indexes: `ix_work_logs_task_date (task_id, activity_date)` (covers per-task listing and period sums), `ix_work_logs_activity_date` (dashboard weekly window). No uniqueness constraint: same-day entries allowed (A-02).

### DB-004 `attachments`

| Column | Type | PK/FK | Null | Default | Notes |
|---|---|---|---|---|---|
| id | INTEGER | PK | no | autoincrement | |
| task_id | INTEGER | FK→tasks.id | no | — | `ON DELETE CASCADE` |
| filename_original | TEXT | | no | — | metadata only; sanitized on download |
| storage_key | TEXT | | no | — | UNIQUE; `<task_id>/<uuid4><ext>` — never user-influenced name |
| size_bytes | INTEGER | | no | — | ≤ 25 000 000 (A-07) |
| content_type | TEXT | | no | — | from extension allow-list |
| uploaded_at | TEXT | | no | UTC now | |

Index: `ix_attachments_task_id`, UNIQUE `ix_attachments_storage_key`.

### DB-005 `application_settings`

| Column | Type | PK | Null | Default | Notes |
|---|---|---|---|---|---|
| key | TEXT | PK | no | — | known keys: `theme`, `default_report_format` (Git keys removed in v1.2) |
| value | TEXT | | no | — | JSON scalar (`"dark"`, `30`, …) |
| updated_at | TEXT | | no | UTC now | |

Upsert semantics; unknown keys rejected at the API, not constrained at DB level.

## 4. Referential integrity and deletion strategy

| Edge | Rule | Rationale |
|---|---|---|
| tasks.project_id → projects.id | `RESTRICT` | deleting a project with tasks must be blocked (A-03, FR-002); user deletes tasks first |
| work_logs.task_id → tasks.id | `CASCADE` | logs have no life outside their task (FR-003) |
| attachments.task_id → tasks.id | `CASCADE` | same; files removed by service + reconciliation (FR-007) |
| attachments file ↔ row | row is source of truth | startup reconciliation quarantines orphan files (never auto-deletes user content) |

All multi-row writes run in a single transaction; the cascade deletes are one `DELETE FROM tasks WHERE id=?` statement (SQLite executes the FK cascades atomically).

## 5. Migration strategy

- SQLx embedded/external migrations in `backend/migrations/`, applied at startup; tracked in `_sqlx_migrations`.
- v1.2 requirement change: `projects.local_repo_path` and the Git settings keys never shipped in `0001_init.sql` (no destructive migration needed; see `TECHNICAL_DECISIONS.md` ADR-013).
- Forward-only, numbered, each file idempotent-safe for its own step; v1.1 ships `0001_init.sql` (all five tables + indexes + pragmas not in file — pragmas apply per connection).
- Migration failure → clear log line + process exit (NFR-009). No downgrade path; "rollback" = restore from backup (FR-013).

## 6. Backup and restore

- **Backup (documented procedure, FR-013):** `VACUUM INTO 'backups/sdlc-<YYYYMMDD-HHMMSS>.db'` (consistent hot snapshot) + copy of `data/attachments/` (including quarantine list state).
- **Restore:** stop app → replace `sdlc.db` (+ delete `-wal`/`-shm`) → replace attachments dir → start (migrations forward-apply if needed).
- **Corruption recovery (see `SECURITY_AND_RISK.md` R-17):** `PRAGMA integrity_check` from the backup/restore screen; WAL replay on clean start; last known good backup is the supported recovery path.
