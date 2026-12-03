# Product Requirements Document — Personal SDLC Tracker

**Version:** 1.1 — Rust Backend Edition
**Status:** BASELINE APPROVED FOR IMPLEMENTATION (v1.1 baseline, frozen 2026-12-03). OQ-017 resolved (strict-hex commit hash, ADR-014). Documentation package is the approved single source of truth; Phase 1 starts only on explicit owner approval.
**Type:** Local-first, single-user web application

Related: `SRS.md` (detail), `SYSTEM_ARCHITECTURE.md`, `OPEN_QUESTIONS.md`.

## 1. Purpose

Enable an individual software developer to record assigned tasks, track SDLC progress, log daily activities, manage project references, retain documentation links and screenshots, reference Git branches and commit hashes on tasks, and generate professional weekly/monthly/custom-period reports for managers. The application is simple, practical, reliable, and optimized for daily developer use.

## 2. Users and goals

| Actor | Role | Goal |
|---|---|---|
| Developer (primary, sole user) | Application user | Low-friction recording of work, progress visibility, accurate manager-facing reports |
| Manager | Report recipient (not an app user) | Clear summaries of delivered work, effort, and blockers |

No authentication, multi-user access, or cloud synchronization in the initial release.

## 3. Approved technology baseline

| Layer | Choice |
|---|---|
| Frontend | React, TypeScript, Vite, Tailwind CSS, shadcn/ui, TanStack Query, React Router, React Hook Form, Zod, Recharts, Lucide Icons — feature-based module structure |
| Backend | Rust, Axum, Tokio, SQLx, Serde, SQLite, Tower (CORS/static/tracing), Tracing, Thiserror |
| Storage | SQLite database + local filesystem for attachments and application data |
| Export libraries | To be finalized after evaluation (genpdf/printpdf, rust_xlsxwriter) — see `TECHNICAL_DECISIONS.md` |

## 4. Functional requirement summary

Full rules live in `SRS.md`; IDs are shared.

| ID | Requirement (short) |
|---|---|
| FR-001 | Dashboard KPIs and activity summaries with defined calculation rules |
| FR-002 | Project create/view/edit/delete/search/filter |
| FR-003 | Task CRUD with full field set, lifecycle, and validation |
| FR-004 | Task search, sorting, filtering |
| FR-005 | Work log add/edit/delete/history |
| FR-006 | Work duration totals per task and per reporting period |
| FR-007 | Attachment upload/download/delete with size/type limits and safe storage |
| FR-008 | Git branch reference: manual branch name + commit hash fields on tasks; displayed in task detail and included in all report formats |
| FR-009 | _DELETED (v1.2 requirement change) — Git↔task association no longer exists; reference fields are plain task text covered by FR-008/FR-010 |
| FR-010 | Report generation (daily/weekly/monthly/custom) in PDF, XLSX, Markdown |
| FR-011 | Settings: preferences, theme, storage info, export prefs |
| FR-012 | Persistence across restarts; versioned schema migrations |
| FR-013 | Local backup and restore of database and attachments |

## 5. Product rules (confirmed direction)

- **No Git execution.** The application does not connect to Git repositories and executes no Git commands (no CLI, no libgit2, no repository configuration). Git branch names and commit hashes are manually entered reference text on tasks.
- Frontend never accesses SQLite directly; all persistence and business logic reside in the backend.
- Data is local-first: SQLite + local filesystem; no cloud services.
- Dark theme is default; interface targets desktop and tablet.
- Reports must be professional and manager-shareable; they report recorded facts and explicitly mark missing data.

## 6. Assumptions (marked, not confirmed)

Assumptions A-01…A-09 below are recorded to keep the design implementable without blocking approval. Each maps to an open question (`OPEN_QUESTIONS.md`).

| ID | Assumption | OQ |
|---|---|---|
| A-01 | Overdue = `target_end_date` before today (user's local date) and task not in COMPLETED/CANCELLED | OQ-004 |
| A-02 | Multiple work logs on the same date are allowed (no overlap prohibition); durations simply sum | OQ-002 |
| A-03 | Project deletion is blocked (409) while tasks reference it — no implicit cascade | OQ-003 |
| A-04 | Task numbers auto-generate as `T-0001` (global sequence) when left blank | OQ-008 |
| A-05 | Setting status to COMPLETED forces progress to 100 and fills `actual_end_date` with today when null | OQ-005 |
| A-06 | Reports include tasks with at least one work log in the period, or open tasks touched (created/updated) in the period | OQ-006 |
| A-07 | Max attachment size 25 MB; allow-list of 13 extensions; 20 attachments per task | OQ-001 |
| A-08 | Server binds 127.0.0.1:8080 by default; CORS restricted to Vite dev/preview origins | OQ-010 |
| A-09 | "Today" for all date-based calculations uses the server host's local date/time zone | OQ-011 |

## 7. Scope boundaries

**In:** modules FR-001…FR-013. **Out:** authentication, team features, cloud sync, time-tracking automation, external issue-tracker integrations, Git mutations, native mobile apps.

## 8. Success measures (proposed)

- Work log entry in under 60 seconds from opening a task.
- Dashboard and filtered task list p95 < 500 ms with 10,000 tasks on reference hardware.
- Report totals reconcile exactly with stored work-log minutes.
- Zero external process execution in the application code (no Git CLI, no shell); Git fields are inert reference text.

## 9. Risks (summary)

Data loss (DB/attachment divergence), unsafe attachment paths, local-network exposure, SQLite lock contention, export library maintenance, ambiguous deletion/time rules, user-entered Git reference data flowing into reports. Details and mitigations: `SECURITY_AND_RISK.md`.
