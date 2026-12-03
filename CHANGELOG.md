# Changelog

All notable changes to SDLC Learning Lab are recorded here. (The application within this project is named Personal SDLC Tracker.)

## [1.0.0] - Initial Public Release

First public release of the repository: complete Phases 1–4 of the v1.1 baseline (documentation baseline frozen 2026-12-03). Note: `1.0.0` denotes the first published release; no git tag has been created yet (tag creation is an owner decision).

### Project and task management

- Projects CRUD with status, dates, and search/filter/sort
- Tasks with automatic numbering (`T-0001`…), priorities, categories, due dates, and progress
- Task lifecycle: `TODO → IN_PROGRESS → IN_REVIEW → BLOCKED → COMPLETED / CANCELLED` with dashboard overdue detection
- Manual Git reference fields: `git_branch` (1–100 chars) and `commit_hash` (strict hex `[0-9a-fA-F]{1,64}`) — reference data only, no Git execution (ADR-013/014)

### Work tracking

- Per-task work logs: date, minutes, description
- Dashboard aggregation: total work minutes, work-log count, 7-day activity series
- Task-detail work-log section with add/edit/delete

### Attachments

- Per-task file uploads: 13-extension allow-list, ≤ 25 MB, sanitized UUID storage keys
- Download, delete, and list with human-readable sizes
- Startup orphan reconciliation into `orphan-quarantine/` (D-14)

### Dashboard and settings

- KPI cards, tasks-by-status pie, tasks-by-priority bars, weekly activity chart
- Recent tasks / recent activities / project overview lists (refined row hierarchy, responsive down to mobile)
- Dark/light theme persisted in SQLite and applied on load without flashing
- Backend connection status card with retry

### Reporting and export

- Backend-authoritative report dataset (inclusion rule A-06, date-range validation, presets daily/weekly/monthly/custom)
- Markdown export (dependency-free)
- Excel export via `rust_xlsxwriter`: named sheets `Summary` / `Tasks` / `Work Logs`, native Excel date serials, autofilters, frozen header rows
- PDF export via `printpdf`: paginated layout with repeating table headers, footer with page numbers
- Reports page with live preview (`GET /api/reports/summary`) and one-click downloads (D-15…D-19)

### Documentation and testing

- Frozen v1.1 documentation package (PRD, SRS, architecture, API, test strategy, security & risk, ADRs, roadmap)
- Indonesian Rust beginner guide walking through the actual Phase 1–4 code
- 45 backend integration tests (including 13 report tests) and 26 frontend Vitest/RTL tests
- Deviation record D-01…D-19 in the README

### Security and validation

- Loopback-only backend bind; no authentication (single-user by design)
- Server-side validation for all inputs (lengths, enums, strict-hex hashes, date rules)
- Attachment type allow-list and UUID-based storage keys (D-13)
- SQLite WAL mode with automatic migrations on startup; `SDLCT_DATA_DIR` override for backup/restore
- `SECURITY.md` scope and reporting policy
