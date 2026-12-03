# Acceptance Criteria — Personal SDLC Tracker

**Purpose:** Measurable criteria per functional requirement, plus the requirement→AC→test-case traceability matrix.
**Related:** `SRS.md`, `TEST_STRATEGY.md`, `API_SPECIFICATION.md`.

Format: Given/When/Then. "API" lines cite endpoint IDs; "DB" lines cite tables.

## 1. Dashboard (FR-001)

**AC-001** Given a database with projects, tasks, and work logs
When `GET /api/dashboard` (API-002) is called
Then every KPI equals the calculation table in SRS FR-001: status/priority counts from `tasks`; overdue = tasks with `target_end_date < today` and status not in {COMPLETED, CANCELLED}; weekly activity = 7-day series ending today; `total_work_minutes` = all-time log sum; recent activities = 10 latest logs with task/project names.

**AC-002** Given a period with zero work logs
When the dashboard is loaded
Then weekly activity shows seven 0-minute days and the recent-activities panel shows the empty state UI-013 (no errors).

## 2. Projects (FR-002)

**AC-003** Given a valid payload
When `POST /api/projects` (API-004) succeeds
Then a Project with status `ACTIVE`, both timestamps set, and `id` ≥ 1 is returned; `name` is unique case-insensitively (duplicate → 409 `CONFLICT`).

**AC-004** Given a project with ≥1 task
When `DELETE /api/projects/:id` (API-007) is called
Then 409 `PROJECT_HAS_TASKS` and the project still exists (AC-004, rule A-03). Given the same project with zero tasks, the call returns 204 and the row is gone (DB `projects`).

## 3. Tasks (FR-003, FR-004)

**AC-005** Given a blank `task_number`
When a task is created (API-009)
Then the stored `task_number` is `T-NNNN` continuing the global sequence (A-04); an explicit conflicting number → 409.

**AC-006** Given a task in `IN_REVIEW`
When `PUT /api/tasks/:id` sets status to `TODO`
Then 409 `INVALID_TRANSITION`; setting it to `COMPLETED` → 200, `progress = 100`, and `actual_end_date` filled with today when previously null (A-05).

**AC-007** Given a task with work logs and attachments
When `DELETE /api/tasks/:id` (API-012) succeeds (204)
Then its logs and attachment rows are gone (DB cascade, DB-003/004), attachment files are removed from disk, and the task is excluded from all lists and the dashboard.

**AC-008** Given 100 tasks across 3 projects
When listing with `project_id=2&status=IN_PROGRESS&search=login&sort=target_end_date&order=asc&page=1&per_page=50`
Then the envelope contains only matching rows, sorted ascending, `total` = full filtered count, and page 2 continues without duplicates (API-008, DB `tasks` indexes).

**AC-009** Given a task payload with `doc_url = "javascript:alert(1)"` or `duration`-style invalid values (`progress = 150`)
When creating/updating (API-009/011)
Then 422 `VALIDATION_ERROR` with field-level `details`; nothing is persisted.

## 4. Work logs (FR-005, FR-006)

**AC-010** Given task T with two logs on the same date (60 and 90 min)
When `GET /api/tasks/:id/logs` (API-013) is called
Then both rows are returned (A-02: no overlap rule), and the task's `total_minutes` = 150; period queries sum only in-range `activity_date`s.

**AC-011** Given a log with `duration_minutes = 0` (or 1441, or missing date)
When posting (API-014)
Then 422 with the offending field named; 201 otherwise. Editing via API-015 cannot change `task_id` (sending it → 422).

## 5. Attachments (FR-007)

**AC-012** Given a 10 MB PNG
When uploading to a task (API-018)
Then 201 with `storage_key = "<task_id>/<uuid>.png"` on disk under the attachment dir, original name preserved in metadata; a 26 MB upload → 413 with no file written and no row; a `.exe` upload → 415.

**AC-013** Given an attachment row whose file was removed externally
When downloading (API-019)
Then 404 with code `STORAGE_ERROR` ("file missing on disk"); the storage-info endpoint reports the inconsistency and the next reconciliation move counts it (orphan/quarantine behavior, API-027).

## 6. Git branch reference (FR-008)

**AC-014** Given a task form with `git_branch = "feature/login"` and `commit_hash = "9f2c1ab"` (manual entry, UI-016)
When the task is created (API-009) or updated (API-011)
Then both values are stored on the `tasks` row (DB-002) and displayed in the task detail view; the application connects to no repository and executes no Git command at any point.

**AC-015** Given commit hash inputs: `a1b2c3d` (short), a 40-char SHA-1 hex string, a 64-char SHA-256 hex string, `A1B2C3D4` (uppercase), `  9f2c1ab  ` (whitespace-padded), and blank
When creating/updating a task (API-009/011)
Then the first six are accepted (whitespace trimmed before validation/storage, blank = NULL). Given `xyz123`, `abc-123`, `commit123`, or a 65-char value
When the same requests are sent
Then 422 `VALIDATION_ERROR` names `commit_hash` (strict hex `[0-9a-fA-F]{1,64}` after trimming, SRS FR-008; OQ-017 resolved); the value is never verified against any repository. Given a `git_branch` violating the 1–100-char/pattern rules
When creating/updating
Then 422 with the field named (branch rules unchanged, no new restrictions).

**AC-016** Given a task whose Git reference fields are set
When a PDF, XLSX, or Markdown report covering the task is generated (API-022/023/024)
Then the task row in each format shows its Git branch and commit hash values (or empty cells), with no attempt to verify them against any repository.

## 7. Reports (FR-010)

**AC-017** Given period P and the inclusion rule A-06
When generating Markdown (API-022)
Then the document contains, in order: period + generated-at header, summary with per-project minutes, one section per project with all FR-010 task fields, per-task work-log detail rows and period totals; filename `sdlc-report_{from}_{to}.md`; zero-activity periods contain the "No recorded activity" section instead of failing.

**AC-018** Given the same period
When generating XLSX (API-023) and PDF (API-024)
Then both open in their respective reference applications, contain the same data set (task rows, log rows, totals), use the same grouping/sort (projects by name; tasks by task_number; logs by date asc), and carry the matching `Content-Disposition` filename.

**AC-019** Given `from > to`, malformed dates, or a 400-day span
When requesting any report format
Then 400 with a clear message; nothing is downloaded.

## 8. Settings (FR-011)

**AC-020** Given default settings
When `PUT /api/settings` sends `{"default_report_format": "xlsx", "theme": "light"}`
Then 200 returns the merged object with those values persisted (DB `application_settings` upsert) and `GET` reflects them after restart; `{"unknown_key": 1}` or out-of-range values → 422 (Git keys are unknown keys after v1.2).

## 9. Persistence, backup (FR-012, FR-013)

**AC-021** Given running data (projects, tasks, logs, attachments, settings)
When the application is stopped and restarted
Then all data is identical (FR-012); migrations run at startup without altering existing rows; an in-flight write interrupted by SIGTERM leaves no torn state (WAL + NFR-014).

**AC-022** Given a backup created per the FR-013 procedure
When the app is stopped, DB + attachments replaced by the backup, and restarted
Then the full prior state is available and migrations forward-apply without error.

## 10. Cross-cutting (NFRs)

**AC-023 (NFR-013)** Given the backend crate source
When the no-process audit gate runs (TC-21/TC-30)
Then the crate contains no process-spawning API (no `std::process`, `tokio::process`, or shell invocation) — the application executes no external commands at all (v1.2: no Git execution of any kind).

**AC-024 (NFR-001)** Given the 10k-task/50k-log reference dataset
When running the load script
Then list endpoints p95 < 200 ms and dashboard < 500 ms on local NVMe; 30-day report generation < 10 s XLSX / 15 s PDF.

**AC-025 (NFR-002)** Given a fully offline machine
When the application runs end-to-end (all workflows 1–10, excluding external doc-link clicks)
Then every feature works without network access (no external calls; verified by firewall test).

## 11. Traceability matrix

| FR | Module | API | DB entity | AC | TC (TEST_STRATEGY) |
|---|---|---|---|---|---|
| FR-001 | Dashboard | API-002 | tasks, work_logs, projects | AC-001, AC-002 | TC-01, TC-02 |
| FR-002 | Projects | API-003…007 | projects | AC-003, AC-004 | TC-03, TC-04 |
| FR-003 | Tasks | API-009…012 | tasks, work_logs, attachments | AC-005…AC-007, AC-009 | TC-05…TC-08, TC-11 |
| FR-004 | Task listing | API-008 | tasks (indexes) | AC-008 | TC-09 |
| FR-005 | Work logs | API-013…016 | work_logs | AC-010, AC-011 | TC-12, TC-13 |
| FR-006 | Durations | API-008/013 | work_logs | AC-010 | TC-13 |
| FR-007 | Attachments | API-017…020, 027 | attachments + FS | AC-012, AC-013 | TC-14…TC-17 |
| FR-008 | Git branch reference | API-009/011, API-022…024 | tasks (git_branch, commit_hash) | AC-014, AC-015, AC-016 | TC-18, TC-19, TC-20, TC-22 |
| FR-009 | _deleted v1.2 (Git↔task association removed; fields covered by FR-008/FR-010)_ | — | — | — | — |
| FR-010 | Reports | API-022…024 | tasks+work_logs+projects | AC-017…AC-019 | TC-23…TC-25 |
| FR-011 | Settings | API-025…027 | application_settings | AC-020 | TC-26 |
| FR-012 | Persistence | startup runner | all | AC-021 | TC-27, TC-28 |
| FR-013 | Backup | procedure + API-027 | all + FS | AC-022 | TC-29 |
| NFR-013 | External process safety | — | — | AC-023 | TC-21, TC-30 |
| NFR-001 | Performance | — | — | AC-024 | TC-31 |
| NFR-002 | Offline | — | — | AC-025 | TC-32 |
