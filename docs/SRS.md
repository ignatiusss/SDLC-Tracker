# Software Requirements Specification — Personal SDLC Tracker

**Purpose:** Decompose the PRD into detailed, testable functional and non-functional requirements.
**Related:** `PRD.md`, `ACCEPTANCE_CRITERIA.md`, `API_SPECIFICATION.md`, `DATABASE_DESIGN.md`.

## 1. Glossary and conventions

| Term | Definition |
|---|---|
| Task | A unit of development work (feature, bug fix, etc.) belonging to a project |
| Work log | One dated activity entry against a task with a duration in minutes |
| Period | Inclusive date range `[from, to]` on `YYYY-MM-DD` calendar dates |
| Git reference | Manually entered branch name / commit hash stored as inert text on a task. The application executes no Git command and reads no repository (v1.2) |
| Terminal status | COMPLETED or CANCELLED (task lifecycle end states) |
| Timestamp | Stored as UTC ISO-8601 text `YYYY-MM-DDTHH:MM:SSZ`; rendered in local time by UI |
| Date | Stored as `YYYY-MM-DD` (calendar date, no time) |

Task status values: `TODO`, `IN_PROGRESS`, `IN_REVIEW`, `BLOCKED`, `COMPLETED`, `CANCELLED`.
Task categories: `FEATURE`, `BUG_FIX`, `ENHANCEMENT`, `MAINTENANCE`, `RESEARCH`, `DOCUMENTATION`.
Priorities: `LOW`, `MEDIUM`, `HIGH`, `CRITICAL`.
Project statuses: `ACTIVE`, `ON_HOLD`, `ARCHIVED`, `COMPLETED`.

## 2. Functional requirements

### FR-001 Dashboard

The dashboard displays, computed by the backend from live data:

| Metric | Calculation rule |
|---|---|
| Total projects | Count of all projects (all statuses) |
| Total tasks | Count of all tasks |
| Tasks by status | Count per each of the 6 status values |
| Tasks by priority | Count per each of the 4 priority values |
| In progress | Tasks with status `IN_PROGRESS` |
| Completed | Tasks with status `COMPLETED` |
| Overdue | `target_end_date IS NOT NULL AND target_end_date < today` AND status not in `{COMPLETED, CANCELLED}` (assumption A-01) |
| Weekly activity | Sum of `duration_minutes` of work logs with `activity_date` in `[today-6, today]` (inclusive, 7-day window ending today), plus per-day series for chart |
| Total work duration | Sum of `duration_minutes` of all work logs (all-time) |
| Recent activities | Latest 10 work logs ordered by `activity_date DESC, id DESC`, joined with task title and project name |
| Project overview | Per project: task total, in-progress count, completed count, total logged minutes |

The weekly activity chart renders the 7-day series (Recharts bar/line). All metrics update after any mutation via query invalidation (see `FRONTEND_ARCHITECTURE.md`).

### FR-002 Project management

CRUD + search/filter.

**Fields:** `id` (auto), `name` (required, 1–120 chars, unique case-insensitive), `description` (0–2000), `repository_url` (optional; must be `http(s)://` or `git@` form — a plain link, never fetched), `status` (enum above, default `ACTIVE`), `created_at`, `updated_at` (server-managed). `local_repo_path` was removed in v1.2 (no repository configuration).

**Deletion behavior:** `DELETE` returns 409 `CONFLICT` if any task references the project (assumption A-03). Otherwise the row is deleted; no attachments or work logs exist directly on projects, so no dependent cleanup is needed. Deleting a project does not touch files on disk.

**Search/filter:** `search` matches name/description case-insensitively; `status` exact-match filter.

### FR-003 Task management

CRUD with the full field set (see `DATABASE_DESIGN.md` for storage):

| Field | Validation rule |
|---|---|
| `task_number` | Required, 1–64 chars, unique. Auto-generate `T-NNNN` (global incrementing, zero-padded to 4) when the client sends blank (assumption A-04). Duplicate → 409. |
| `project_id` | Must reference an existing project |
| `title` | Required, 1–200 chars |
| `doc_url` | Optional; must be `http://` or `https://` (reject `javascript:`, relative, or other schemes) |
| `git_branch` | Optional, 1–100 chars, chars `[A-Za-z0-9/._-]` (reference field, SRS FR-008) |
| `description`, `result_summary`, `notes_blockers` | Optional text, each ≤ 20,000 chars |
| `category`, `priority` | Enums; `priority` default `MEDIUM` |
| `assigned_person` | Optional, 1–100 chars |
| `assigned_date`, `start_date`, `target_end_date`, `actual_end_date` | Optional dates `YYYY-MM-DD`; no cross-field date enforcement at save time (documented choice; see OQ-013) |
| `status` | Enum, default `TODO`; transitions validated per lifecycle below |
| `progress` | Integer 0–100, default 0 |
| `commit_hash` | Optional; null, or strict hex `[0-9a-fA-F]{1,64}` after trimming whitespace (OQ-017 resolved — SRS FR-008) |

**Lifecycle (status transitions, enforced server-side; 409 `INVALID_TRANSITION` otherwise):**

```
TODO ──▶ IN_PROGRESS ──▶ IN_REVIEW ──▶ COMPLETED
  │          │  ▲            │
  │          ▼  │            ▼
  └──────── BLOCKED ◀────────┘
(any non-terminal) ──▶ CANCELLED
COMPLETED, CANCELLED are terminal.
```

- From `TODO`: → `IN_PROGRESS`, `BLOCKED`, `CANCELLED`.
- From `IN_PROGRESS`: → `IN_REVIEW`, `BLOCKED`, `COMPLETED`, `CANCELLED`.
- From `IN_REVIEW`: → `IN_PROGRESS` (rework), `BLOCKED`, `COMPLETED`, `CANCELLED`.
- From `BLOCKED`: → `IN_PROGRESS`, `CANCELLED`.
- `COMPLETED` auto-rules (assumption A-05): `progress` is forced to 100; if `actual_end_date` is null it is set to today.
- `created_at` set at insert; `updated_at` refreshed on every change.

**Task deletion:** Cascades to its work logs and attachment rows; referenced attachment files are removed from disk (best-effort, logged on failure). This is the only cascading delete in the schema (see `DATABASE_DESIGN.md`).

### FR-004 Task search, sorting, filtering

`GET /api/tasks` supports: `project_id`, `status`, `priority`, `category` (exact), `search` (ILIKE on title/task_number/description), `target_from`/`target_to` (date range on `target_end_date`), `sort` (`created_at` default, `updated_at`, `target_end_date`, `title`, `progress`), `order` (`asc|desc`), `page`, `per_page` (default 50, max 200). Returns paginated envelope (see `API_SPECIFICATION.md` §2).

### FR-005 Work log management

Fields: `id`, `task_id` (required, existing task), `activity_date` (required date), `description` (0–2000), `duration_minutes` (required integer, 1–1440), `created_at`, `updated_at`.

- Add: `POST /api/tasks/:id/logs` (parent task must exist; 404 otherwise).
- Edit/delete: `PUT`/`DELETE /api/logs/:id`; editing `task_id` is not allowed (a log belongs to one task) — the task association is immutable after creation.
- History: list per task, filterable by `from`/`to`, paginated.
- **Overlapping logs (A-02):** multiple entries per date are allowed; no de-duplication, no overlap prohibition. Totals are simple sums.
- Future `activity_date` values are allowed (planning).

### FR-006 Duration calculation

- Per task: `SUM(duration_minutes)` of its logs (all-time and optionally by period).
- Per reporting period: `SUM` for logs whose `activity_date` falls in the inclusive `[from, to]`.
- Returned to UI as minutes; UI renders `Hh Mm`. Backend also returns `total_minutes` on the task object.

### FR-007 Attachments

- Upload: `POST /api/tasks/:id/attachments` as multipart (`file` field).
- Limits (A-07, confirmed values pending OQ-001): max 25 MB per file; allowed types (by extension): `png, jpg, jpeg, gif, webp, pdf, md, txt, csv, xlsx, docx, pptx, zip`; max 20 attachments per task.
- Sanitization: original filename stored only as metadata; on disk the file is stored as `<task_id>/<uuid4><ext>` under the data directory. Path traversal is structurally impossible (UUID name). Original names with duplicate values are preserved in metadata without collision.
- Download: `GET /api/attachments/:id` streams the file with `Content-Type` (from stored metadata) and `Content-Disposition: attachment; filename="<original name>"` (original name re-sanitized at send time: strip path separators, control chars).
- Delete: row + file removed in one operation; file-removal failure is logged and surfaced in Settings → Storage info as "orphaned files: N" (reconciliation pass).
- Upload failure handling: rejected types → 415; oversized → 413; task missing → 404; disk error → 500 with code `STORAGE_ERROR`. Partial uploads are streamed and discarded on limit breach; no row is created.
- Orphan cleanup: immediate best-effort on delete + startup reconciliation (file without row → moved to `orphan-quarantine/` folder, not deleted).

### FR-008 Git branch reference (v1.2 — replaces Git integration)

Tasks carry two ordinary manually entered text fields; the application connects to no repository and executes no Git command:

| Field | Validation rule |
|---|---|
| `git_branch` | Optional; manual text, 1–100 chars after trimming, pattern `[A-Za-z0-9/._-]` (no additional naming restrictions); blank = no reference |
| `commit_hash` | Optional; **strict hexadecimal** (OQ-017 resolved): 1–64 chars of `[0-9a-fA-F]` after trimming leading/trailing whitespace; short hashes allowed (SHA-1 full = 40, SHA-256 full = 64); blank/omitted = NULL |

Commit hash validation examples (normative):
- Valid: `a`, `a1b2c3d`, `a1b2c3d4e5f6789012345678901234567890abcd` (40), `A1B2C3D4` (uppercase allowed).
- Invalid → 422: `xyz123` (non-hex chars), `abc-123` (hyphen), `commit123` (letters beyond f), any value > 64 chars after trimming.
- Whitespace: trimmed before validation (`  9f2c1ab  ` → valid `9f2c1ab`).

Rules:
- Entered in the task create/edit form (Links group, UI-016); shown in the task detail view. Frontend applies the identical validation for UX; the backend is authoritative (NFR-005) and invalid values return 422 `VALIDATION_ERROR` per `SYSTEM_ARCHITECTURE.md` §4.
- Included in the PDF, XLSX, and Markdown report rows for the task (FR-010).
- Values are inert reference data: existence is **never** verified; no repository connection, no Git command, no fetch of any kind. The application has **no external process execution of any kind** (NFR-013).
- No project-level repository configuration exists after v1.2 (`local_repo_path` and Git inspection settings were removed; see `TECHNICAL_DECISIONS.md` ADR-013).

### FR-009 _DELETED (v1.2 requirement change)_

Git↔task association (inspecting repositories to relate them to tasks) no longer exists. The remaining need — showing which branch/commit a task points at — is covered by FR-008 (fields) and FR-010 (report inclusion). ID retained for traceability.

### FR-010 Report generator

- Periods: presets Daily (today), Weekly (current ISO week Mon–today), Monthly (current month start–today), Custom (`from`/`to`, both inclusive; `from <= to`, else 400/422; range cap 370 days).
- Formats: Markdown, XLSX, PDF. All three render the same data set.
- Inclusion rule (A-06, pending OQ-006): a task is included when it has ≥1 work log in the period **or** it is open (status not terminal) and was created or updated within the period.
- Content per report: period label, generated-at, summary block (totals: tasks in scope, minutes by project), then per project → tasks table with: project name, task number, task title, category, priority, status, progress, Git branch, commit hash, doc link, work-log details (date, description, minutes per log), total work duration for the period, result/implementation summary, blockers/notes.
- Grouping/sorting: projects by name, tasks by `task_number` ascending within project; work logs by `activity_date` ascending.
- Empty period → report still generated with an explicit "No recorded activity" section.
- Delivery: backend renders a document; endpoint streams it with `Content-Disposition: attachment; filename="sdlc-report_{from}_{to}.{ext}"`.
- Failure: rendering or I/O error → 500 `EXPORT_FAILED`; Markdown must not depend on any external library (string assembly only).

### FR-011 Settings

Stored in `application_settings` (key → JSON value):

| Key | Type/default | Meaning |
|---|---|---|
| `theme` | `"dark"` | UI theme preference (dark default; light optional) |
| `default_report_format` | `"pdf"` | `pdf` \| `xlsx` \| `markdown` |

Git configuration keys (`git_commit_limit`, `git_executable`) were removed in v1.2 (no Git integration; ADR-013).

`GET /api/settings` returns merged defaults + stored values. `PUT` upserts a subset; unknown keys → 422. Storage information (data dir, DB size, attachment dir usage, orphan count) is read-only via `GET /api/config` + `GET /api/settings/storage-info` (documented in API spec).

### FR-012 Persistence and migrations

- SQLite is the system of record; attachments live on the local filesystem; both survive restarts.
- Schema changes only via sequential, numbered SQL migrations applied automatically at startup (SQLx migrations runner). No destructive migration in v1.1; migration failure → application refuses to start with a clear log message.
- Connection pragmas on every open: `journal_mode=WAL`, `foreign_keys=ON`, `busy_timeout=5000`.

### FR-013 Backup and restore

- Backup = consistent DB snapshot + attachment directory copy. Recommended method: `VACUUM INTO '<dir>/sdlc-backup-<timestamp>.db'` (consistent snapshot even with writers active) + copy of the attachments directory.
- Restore = stop application, replace DB file, replace attachments directory, restart (migrations are forward-only; older-DB restore is fine, newer-DB-onto-older binary is not supported).
- These are documented procedures for the user (Settings page shows them); no automatic scheduled backup in v1.1 (out of scope).

## 3. Non-functional requirements

| ID | Requirement |
|---|---|
| NFR-001 | **Performance:** with 10,000 tasks / 50,000 logs on local NVMe, list endpoints p95 < 200 ms and dashboard < 500 ms; report generation for a 30-day period < 10 s (XLSX), < 15 s (PDF). |
| NFR-002 | **Local-first/offline:** zero external network calls at runtime. The application is fully functional with the network disabled. |
| NFR-003 | **Data integrity:** single-writer model; all multi-statement changes in one transaction; FKs enforced; cascade rules exactly as in FR-003/FR-007; no data is ever silently dropped. |
| NFR-004 | **Security (local):** default bind address `127.0.0.1`; CORS restricted to Vite dev/preview origins; attachment storage immune to path traversal (FR-007); no external process execution of any kind (NFR-013); URL fields scheme-validated; no secrets in settings; uploads reject non-allow-listed types. |
| NFR-005 | **Input validation:** every endpoint validates all inputs at the service layer; violations → 422 with field-level details. Malformed bodies → 400. No trust in frontend validation. |
| NFR-006 | **Error handling:** all errors mapped to the consistent envelope (`API_SPECIFICATION.md` §3); no panic propagates into a request path (handler boundary catches and logs); unexpected errors → 500 `INTERNAL` with a logged error ID. |
| NFR-007 | **Maintainability:** layered backend (`routes → handlers → services → repositories → database`), `cargo clippy` and `cargo fmt` clean, public items documented; frontend feature-based modules, no cross-feature imports except via `shared/`. |
| NFR-008 | **Backup/restore:** FR-013 procedures must work without loss of committed data; documented on Settings page. |
| NFR-009 | **Migration:** versioned, forward-only, applied idempotently at startup; rollback is "restore from backup", not schema downgrades. |
| NFR-010 | **Logging:** `tracing` with structured fields; JSON file sink under `data/logs/` + stdout; levels configurable; sensitive data (full paths) may be logged but credentials are out of scope — never log file contents. |
| NFR-011 | **Responsive design:** usable at 768 px (tablet) and 1280 px (desktop); sidebar collapses to icon rail below 1024 px; tables become stacked cards on narrow widths. |
| NFR-012 | **File storage safety:** upload limits, type allow-list, UUID storage keys, reconciliation pass — as in FR-007. |
| NFR-013 | **External process safety:** the application spawns no external processes at all (no Git CLI, no shell, no subprocess crate). Git branch/commit fields are inert reference text (FR-008); the no-process invariant is enforced by an audit gate (TC-21/TC-30). |
| NFR-014 | **Reliability on shutdown:** graceful shutdown drains in-flight requests (Tokio signal handling); WAL checkpoint on shutdown; no data loss on Ctrl+C. |

## 4. Out of scope (restated)

Authentication, multi-user, cloud sync, any Git execution or repository access (including read-only inspection — v1.2), automatic time capture, issue-tracker webhooks, native apps, scheduled backups, schema downgrade.

## 5. Traceability

Every FR has one or more ACs in `ACCEPTANCE_CRITERIA.md` (matrix there). NFRs are covered by TC entries in `TEST_STRATEGY.md` and mitigations in `SECURITY_AND_RISK.md`.
