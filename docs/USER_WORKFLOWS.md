# User Workflows — Personal SDLC Tracker

**Purpose:** The required user journeys, step by step, with the API/database touchpoints each implies. (v1.2: the Git-configuration and Git-inspection journeys were removed with the Git integration; Git is now a manual branch/commit reference on tasks.)
**Related:** `SRS.md`, `API_SPECIFICATION.md`, `UI_UX_SPECIFICATION.md`.

Conventions: every write ends with a toast + query invalidation; every destructive action has a confirm dialog; every read view has loading/empty/error states (`UI_UX_SPECIFICATION.md` UI-012…UI-014).

## 1. First application launch
1. User starts the backend (terminal or packaged launcher). Data dir created, SQLite initialized, migration `0001_init.sql` applied, orphan reconciliation runs, server binds `127.0.0.1:8080`.
2. Frontend loads → Dashboard: empty states with CTAs ("Create your first project").
3. No onboarding modal; Settings shows storage info and backup guide.

## 2. Create project
1. Projects page → "New project" → dialog (name required; description; repository URL — a plain link, never fetched; status default ACTIVE).
2. Submit → Zod client gate → `POST /api/projects` → 201 → list refresh, toast "Project created".
3. Failures: name conflict → inline 409 message; bad URL scheme → field error.
```mermaid
flowchart LR
  A[Projects] --> B[New project dialog] --> C{valid?}
  C -- yes --> D[POST /api/projects] --> E[201 → refresh + toast]
  C -- 409/422 --> F[inline errors, stay in dialog]
```

## 3. Create task (incl. Git branch reference)
1. Tasks page → "New task" → form (project, task number auto if blank, title, category, priority, dates, optional Git reference group: branch name (manual text, 1–100 chars) + commit hash (strict hex `[0-9a-fA-F]{1,64}` after trimming, OQ-017 resolved) — plain reference data, no repository access; doc URL, description).
2. Submit → `POST /api/tasks` → 201 → row appears; initial status TODO. Branch/commit values are stored on the task and shown in the detail view.
3. 409 duplicate number → inline; 404 unknown project → toast suggesting project creation.

## 4. Update task progress
1. Task list or detail → edit (PUT full-update form) or quick status dropdown on the row. The user may also update the Git branch/commit reference in the same form.
2. Status changes validate against the lifecycle (SRS FR-003); illegal → 409 message "IN_REVIEW → TODO not allowed".
3. Choosing COMPLETED: progress auto 100, `actual_end_date` auto-today (A-05) — UI shows both as read-only at that moment.
4. `updated_at` bumps; dashboard/overview reflect on next invalidation.

## 5. Add daily work log
1. Task detail → Work Logs tab → "Add log" (date default = today, description, duration minutes).
2. `POST /api/tasks/:id/logs` → 201; total minutes chip updates; same-day entries allowed (A-02).
3. History list supports period filter; totals per period computed from logs (FR-006).
```mermaid
flowchart LR
  A[Task detail → Work Logs] --> B[Add log form] --> C{1..1440 min?}
  C -- yes --> D[POST log] --> E[201 → refresh history + totals + toast]
  C -- no / 422 --> F[field error]
```

## 6. Upload screenshot
1. Task detail → Attachments tab → drop zone / file picker → `POST /api/tasks/:id/attachments` (multipart).
2. 201 → thumbnail/row with original name + size + date. 413 → "file exceeds 25 MB"; 415 → "type not allowed (see allowed list)".
3. Download = API-019 stream (blob download). Delete = confirm → API-020.

## 7. Generate weekly report
1. Reports page → preset "Weekly" (defaults: current ISO week Mon→today; editable range).
2. Format picker (default from settings) → "Generate" → `GET /api/reports/{fmt}?from&to` → browser download `sdlc-report_from_to.ext`. Task rows include Git branch and commit hash where set.
3. UI preview for Markdown: rendered side panel with the same content block order as SRS FR-010; PDF/XLSX download only.
4. Empty period → download still succeeds with "No recorded activity" section; UI pre-warns when zero logs in range.

## 8. Generate monthly report
Same as 7 with preset "Monthly" (first-of-month→today). Ranges > 370 days → 400, UI prevents.

## 9. Backup application data
1. Settings → Backup card: "Create backup" (documented procedure, FR-013): stop writes → backend runs `VACUUM INTO backups/sdlc-<ts>.db` and copies attachments (v1.1 ships the procedure + optional in-app trigger if OQ-009 resolves to in-app).
2. UI shows last backup time/size (from storage-info), "Open backups folder" action.

## 10. Restore application data
1. Stop app → replace `data/sdlc.db` (and WAL files) with backup copy → replace `data/attachments/` from backup folder → start. Migrations forward-apply automatically.
2. Settings shows DB version + startup diagnostics ("started from restored DB" if version differs from last).

## Traceability (workflow → API)

| WF | API calls |
|---|---|
| 1 | startup: migrations, reconciliation; UI: API-002, API-025, API-027 |
| 2 | API-004/006 |
| 3 | API-009 (incl. Git reference fields) |
| 4 | API-011 (incl. Git reference updates) |
| 5 | API-014/015/016/013 |
| 6 | API-018/019/020/017 |
| 7, 8 | API-022/023/024 |
| 9, 10 | FR-013 procedure (API-027 diagnostics) |

(Git-configuration and Git-activity journeys were removed in v1.2; see `TECHNICAL_DECISIONS.md` ADR-013.)
