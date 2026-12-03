# REST API Specification — Personal SDLC Tracker

**Purpose:** Complete API contract between the React frontend and the Rust backend.
**Related:** `SRS.md`, `DATABASE_DESIGN.md`, `SYSTEM_ARCHITECTURE.md` (§4 error envelope, §5 sequences).

## 1. Conventions

- Base URL: `http://127.0.0.1:8080` (A-08). JSON `application/json; charset=utf-8` except where noted.
- Dates: `YYYY-MM-DD`. Timestamps: UTC ISO-8601 `YYYY-MM-DDTHH:MM:SSZ`.
- Enums arrive in wire form: `FEATURE`, `BUG_FIX`, `IN_PROGRESS`, … (same strings as DB checks).
- Success responses: entity or array directly (no wrapper).
- **Pagination envelope** (list endpoints): `GET /api/projects`, `/api/tasks`, `/api/tasks/:id/logs`
  ```json
  { "items": [], "page": 1, "per_page": 50, "total": 123 }
  ```
  `page` ≥ 1, `per_page` default 50, max 200 (values outside → 400).
- **Error envelope** (all failures):
  ```json
  { "error": { "code": "VALIDATION_ERROR", "message": "...", "details": [] } }
  ```
  `details[]` items: `{"field": "...", "reason": "..."}` (422) or empty.
- **Status code map:**

| Code | Meaning / codes |
|---|---|
| 200 | success |
| 201 | created |
| 204 | deleted, no body |
| 400 | malformed body/query (`BAD_REQUEST`), invalid `per_page`, invalid report range shape |
| 404 | `NOT_FOUND`; on `GET /api/attachments/:id`, code `STORAGE_ERROR` when the row exists but the file is missing on disk |
| 409 | `CONFLICT` (duplicate task number / project name / attachment cap reached), `INVALID_TRANSITION`, `PROJECT_HAS_TASKS` |
| 413 | `PAYLOAD_TOO_LARGE` (upload > 25 MB, A-07) |
| 415 | `UNSUPPORTED_MEDIA_TYPE` (extension not in allow-list) |
| 422 | `VALIDATION_ERROR` (field rules, FR-003/FR-005/FR-011) |
| 500 | `EXPORT_FAILED`, `STORAGE_ERROR`, `DATABASE_ERROR`, `INTERNAL` |
| _503_ | _removed in v1.2 — `GIT_OPERATION_FAILED` no longer exists (no Git subprocess) |

## 2. Endpoints

### API-001 `GET /api/config`
Read-only runtime config for the UI (Settings → Storage info).
Response 200:
```json
{ "app_version": "1.1.0", "bind": "127.0.0.1:8080", "data_dir": "/…/data",
  "db_path": "…/sdlc.db", "attachment_dir": "…/attachments",
  "limits": { "max_upload_mb": 25, "max_attachments_per_task": 20 } }
```

### API-002 `GET /api/dashboard`
Dashboard KPIs (rules: SRS FR-001). No parameters.
```json
{ "total_projects": 4, "total_tasks": 87,
  "tasks_by_status": { "TODO": 5, "IN_PROGRESS": 12, "IN_REVIEW": 3, "BLOCKED": 2, "COMPLETED": 60, "CANCELLED": 5 },
  "tasks_by_priority": { "LOW": 20, "MEDIUM": 41, "HIGH": 20, "CRITICAL": 6 },
  "in_progress": 12, "completed": 60, "overdue": 4,
  "weekly_activity": { "total_minutes": 960,
    "days": [ { "date": "2026-11-27", "minutes": 180, "log_count": 3 }, /* …7 days… */ ] },
  "total_work_minutes": 51540,
  "recent_activities": [ { "work_log_id": 912, "activity_date": "2026-12-03", "description": "…",
                            "duration_minutes": 90, "task_title": "…", "task_number": "T-0042", "project_name": "…" } ],
  "project_overview": [ { "project_id": 1, "name": "…", "task_total": 30, "in_progress": 4,
                           "completed": 20, "total_minutes": 30120 } ] }
```

### API-003 `GET /api/projects`
Query: `search`, `status`, `sort` (`updated_at` default | `name` | `created_at`), `order`, `page`, `per_page` → paginated envelope of Project. 400 on bad params.

### API-004 `POST /api/projects`
Body:
```json
{ "name": "Billing Service", "description": "…", "repository_url": "https://git.example.com/billing",
  "status": "ACTIVE" }
```
Validation: name 1–120 (422), unique case-insensitive (409 `CONFLICT`), URL scheme (422). (`local_repo_path` was removed in v1.2; sending it is an unknown field → 422.) Response 201: Project.

### API-005 `GET /api/projects/:id` → 200 Project | 404.

### API-006 `PUT /api/projects/:id`
Full update with API-004 body (same rules). 409 on name conflict with another project. 200: Project.

### API-007 `DELETE /api/projects/:id`
204 on success. 409 `PROJECT_HAS_TASKS` if tasks reference it (A-03). 404 if missing.

### API-008 `GET /api/tasks`
Query (SRS FR-004): `project_id`, `status`, `priority`, `category`, `search`, `target_from`, `target_to`, `sort` (`created_at` default | `updated_at` | `target_end_date` | `title` | `progress`), `order` (default `desc`), `page`, `per_page`.
Paginated envelope of Task. Task DTO:
```json
{ "id": 42, "task_number": "T-0042", "project_id": 1, "title": "…", "doc_url": "", "git_branch": "main",
  "description": "…", "category": "FEATURE", "priority": "MEDIUM", "assigned_person": "Tommy",
  "assigned_date": "2026-11-20", "start_date": "2026-11-24", "target_end_date": "2026-12-05",
  "actual_end_date": null, "status": "IN_PROGRESS", "progress": 40, "commit_hash": "9f2c1ab",
  "result_summary": "", "notes_blockers": "waiting on API keys",
  "created_at": "2026-11-20T03:00:00Z", "updated_at": "2026-12-02T09:15:00Z", "total_minutes": 315 }
```
(`total_minutes` = all-time log sum, FR-006.)

### API-009 `POST /api/tasks`
Body = Task DTO without `id`/`total_minutes` (task_number optional → auto `T-NNNN`, A-04).
Validation: FR-003 table (422), incl. `commit_hash` strict hex `[0-9a-fA-F]{1,64}` after trimming and `git_branch` 1–100-char pattern (SRS FR-008, OQ-017 resolved/ADR-014); project must exist (404); status initial value only `TODO` (422); duplicate task_number → 409. Response 201: Task.

### API-010 `GET /api/tasks/:id`
200 Task (with `total_minutes`) | 404.

### API-011 `PUT /api/tasks/:id`
Full update; same field validation as API-009 (incl. `commit_hash` strict hex, SRS FR-008). Transition rules (FR-003): illegal `status` change → 409 `INVALID_TRANSITION` (same-state PUT is a no-op on transition check). COMPLETED auto-rules apply (A-05). 200: Task.

### API-012 `DELETE /api/tasks/:id`
Cascades logs + attachments rows (DB-003/004); attachment files removed best-effort, failures surfaced in storage-info orphan count. 204 | 404.

### API-013 `GET /api/tasks/:id/logs`
Query: `from`, `to` (inclusive, optional), `sort` (`activity_date` default | `created_at`), `order` (default `asc`), `page`, `per_page`. 200 paginated envelope of WorkLog; 404 unknown task.
```json
{ "id": 912, "task_id": 42, "activity_date": "2026-12-02", "description": "…",
  "duration_minutes": 120, "created_at": "…", "updated_at": "…" }
```

### API-014 `POST /api/tasks/:id/logs`
Body:
```json
{ "activity_date": "2026-12-02", "description": "Implemented export service", "duration_minutes": 120 }
```
Validation: date format (422), duration 1–1440 (422), parent task 404. Same-day duplicates allowed (A-02). 201: WorkLog.

### API-015 `PUT /api/logs/:id`
Body: `activity_date`, `description`, `duration_minutes` (same rules). `task_id` not updatable (422 if sent). 200: WorkLog | 404.

### API-016 `DELETE /api/logs/:id` → 204 | 404.

### API-017 `GET /api/tasks/:id/attachments`
Array of Attachment (no pagination — cap 20, A-07):
```json
{ "id": 7, "task_id": 42, "filename_original": "login-bug.png",
  "storage_key": "42/3f9a…-b21c.png", "size_bytes": 204881, "content_type": "image/png",
  "uploaded_at": "2026-12-01T08:00:00Z" }
```
404 unknown task.

### API-018 `POST /api/tasks/:id/attachments`
`multipart/form-data`, single field `file`. Errors: 404 task, 413 size, 415 type, 422 missing field, 409 `CONFLICT` when the task already holds 20 attachments (cap, A-07), 500 `STORAGE_ERROR`. 201: Attachment.

### API-019 `GET /api/attachments/:id` (download)
Streams file. Headers: `Content-Type` (stored), `Content-Length`, `Content-Disposition: attachment; filename="<sanitized original name>"`. 404 when the row is missing; 404 with code `STORAGE_ERROR` ("file missing on disk") when the row exists but the file is gone — the row is kept and the inconsistency is counted in API-027 storage info.

### API-020 `DELETE /api/attachments/:id`
Removes row + file (best-effort; orphan count increments on failure). 204 | 404.

### API-021 _DELETED (v1.2 requirement change)_

Was `GET /api/git/:projectId` (read-only repository inspection). Git integration was removed: the application no longer connects to repositories or executes Git commands. The ID is reserved so API-022 onward keep stable numbering. Git branch/commit are now ordinary task fields carried by API-009/API-011 and reported by API-022…024 (SRS FR-008).

### API-022 `GET /api/reports/markdown`
Query: `from`, `to` (inclusive dates; both optional → defaults: `from` = Monday of current ISO week, `to` = today (A-09); 400 if present but malformed; 400 if `from > to`; 400 if span > 370 days).
Inclusion rule A-06 (SRS FR-010). Response: `text/markdown` with `Content-Disposition: attachment; filename="sdlc-report_{from}_{to}.md"`. 500 `EXPORT_FAILED` on render/IO error (no partial bytes sent).
Content blocks (identical data set across all three formats, §API-022/023/024): report header (period, generated-at, defaults note), summary (tasks in scope, minutes total and by project), per-project task sections with all FR-010 fields, work-log detail rows, "No recorded activity" section when empty.

### API-023 `GET /api/reports/excel`
Same query, inclusion rule, error handling as API-022. Response: `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet`, filename `sdlc-report_{from}_{to}.xlsx`. Sheet layout: one "Summary" sheet + one "Tasks" sheet (project grouped) + one "Work Logs" sheet.

### API-024 `GET /api/reports/pdf`
Same query, inclusion rule, error handling as API-022. Response: `application/pdf`, filename `sdlc-report_{from}_{to}.pdf`; paginated layout defined in `BACKEND_ARCHITECTURE.md` §1 (export layout note).

### API-025 `GET /api/settings`
Merged view:
```json
{ "theme": "dark", "default_report_format": "pdf" }
```

### API-026 `PUT /api/settings`
Body: any subset of the keys above. Validation: `theme ∈ {dark,light}`, `default_report_format ∈ {pdf,xlsx,markdown}` (422 otherwise; unknown keys → 422; Git keys were removed in v1.2 and are unknown keys). Upserts rows. 200: merged settings.

### API-027 `GET /api/settings/storage-info`
```json
{ "data_dir": "…", "db_size_bytes": 1048576, "attachment_dir": "…",
  "attachments_count": 34, "attachments_bytes": 98765432, "orphaned_files": 1,
  "quarantine_count": 1, "disk_free_bytes": 123456789012 }
```
Read-only diagnostics (orphan/quarantine from reconciliation pass, FR-007).

## 3. Error format (normative)

All non-2xx responses carry the envelope of `SYSTEM_ARCHITECTURE.md` §4 with the `code` from §1's status map. 422 `details[]` lists every violated field (no fail-fast on first error).

## 4. CORS

Allowed origins (dev): `http://localhost:5173`, `http://localhost:4173`. Methods: all used; headers: `Content-Type` (incl. multipart), `Content-Disposition` read by browser. No credentials. Production (same-origin static serving) needs no CORS.

## 5. Coverage check

| SRS module | Endpoints |
|---|---|
| FR-001 dashboard | API-002 |
| FR-002 projects | API-003…007 |
| FR-003/004 tasks | API-008…012 |
| FR-005/006 work logs | API-013…016 |
| FR-007 attachments | API-017…020, API-027 |
| FR-008 Git branch reference | API-009/011 (task fields), API-022…024 (report content) |
| FR-009 (deleted v1.2) | no endpoint — Git↔task association removed; see FR-008 |
| API-021 (deleted v1.2) | no endpoint — Git inspection removed; ID reserved |
| FR-010 reports | API-022…024 |
| FR-011 settings | API-025…027 |
| FR-012/013 persistence/backup | no endpoint in v1.1 (migration at startup; backup documented procedure, OQ-009) |
