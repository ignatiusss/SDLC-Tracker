# Personal SDLC Tracker

**Product:** Personal SDLC Tracker v1.1 (Rust Backend Edition)
**Baseline status:** BASELINE APPROVED FOR IMPLEMENTATION — frozen 2026-12-03 (see "Baseline freeze record" below).
**Phase:** Phase 1 (Project Foundation) completed 2026-12-03; **Phase 2 (Core Management + Theme Settings) completed 2026-12-03** — projects/tasks CRUD, real-data dashboard, search/filter/sort, light/dark theme persisted in SQLite. Phase 3 (Work Log) starts only on explicit owner approval.

This repository contains the documentation baseline (`docs/` + this file) and the application:

```
frontend/   React + TypeScript + Vite (dashboard, projects, tasks, task detail, settings/theme)
backend/    Rust + Axum + SQLx + SQLite (all REST endpoints, migrations, validation)
data/       canonical application data: sdlc-tracker.sqlite + attachments/ (gitignored)
docs/       frozen v1.1 documentation baseline + RUST_BEGINNER_GUIDE.md + screenshots/
```

## How to run (local development)

Prerequisites: Rust stable (Cargo), Node.js + npm, Xcode Command Line Tools (macOS).

Terminal 1 — backend (creates `data/sdlc-tracker.sqlite` at the **repository root** and runs migrations on start):

```bash
cd backend
cargo run                      # serves http://127.0.0.1:3000
RUST_LOG=debug cargo run       # ... with verbose logging
```

**Canonical database path (Phase 2 pre-flight, brief §3):** `data/sdlc-tracker.sqlite` at the repository root. The backend resolves it from `CARGO_MANIFEST_DIR` (compile-time: `backend/` → its parent = project root), so the location is identical no matter which terminal directory you start from. Migrations resolve the same way (`backend/migrations`). `SDLCT_DATA_DIR` still overrides both for backup/restore workflows.

> Pre-flight finding: during Phase 1 the app created `backend/data/sdlc-tracker.sqlite` (relative to the terminal CWD). Both files existed when Phase 2 started; the root `data/` copy was established as canonical and all existing data is in it. The stale `backend/data/` folder (0 rows) may be deleted once you are satisfied.

Terminal 2 — frontend (Vite dev server with hot reload):

```bash
cd frontend
npm install                    # once (creates node_modules + package-lock.json)
npm run dev                    # serves http://localhost:5173
```

Open http://localhost:5173 — the Dashboard shows a **Connected** badge when the backend is reachable (GET /api/health), a **Disconnected** badge + Retry button otherwise. Projects, Tasks, and Task detail work end-to-end against the local SQLite; the Settings page exposes the Light/Dark theme switch (persisted in `application_settings`) plus live storage info from GET /api/config.

Useful commands:

| Task | Command |
|---|---|
| Backend tests | `cd backend && cargo test` |
| Backend lint/format check | `cd backend && cargo fmt --check && cargo clippy --all-targets` |
| Frontend type check | `cd frontend && npm run typecheck` |
| Frontend production build | `cd frontend && npm run build` |
| Verify the built frontend | `cd frontend && npm run preview` (serves dist/ on :4173) |

## Deviations from the frozen documentation

### Phase 1 owner decisions (approved in the Phase 1 brief, 2026-12-03)

These override the assumption defaults in `docs/`:

| # | Deviation | Frozen docs said | Phase 1 decision |
|---|---|---|---|
| D-01 | Backend port | `127.0.0.1:8080` (A-08/OQ-010 proceed-with) | `127.0.0.1:3000` |
| D-02 | Database filename | `data/sdlc.db` | `data/sdlc-tracker.sqlite` |
| D-03 | Health endpoint | not in the frozen API spec | added `GET /api/health` with `{"success", "message"}` shape (brief STEP 2) |
| D-04 | Backend module layout | layered routes/handlers/services/repositories (SYSTEM_ARCHITECTURE) | beginner-friendly flat `main/db/models/routes/handlers` (learning project; layers can follow later) |
| D-05 | Frontend module layout | feature-based `features/<domain>` | simple `pages/ + components/{ui,layout,shared} + services/ + types/` (learning project; feature split can follow) |
| D-06 | `GET /api/config` response | entity directly (no wrapper) | unchanged — the `{"success","message"}` wrapper applies to `/api/health` only |

### Phase 2 decisions (recorded per the Phase 2 brief §13)

| # | Deviation | Frozen docs / brief expected | Phase 2 decision + impact |
|---|---|---|---|
| D-07 | Canonical database path | two possible locations after Phase 1 (`data/` vs `backend/data/`) | one canonical `data/sdlc-tracker.sqlite` at the repo root, resolved via `CARGO_MANIFEST_DIR` (CWD-independent); migration folder resolved the same way; `SDLCT_DATA_DIR` override kept. No data loss: the root file is the live one, the stale `backend/data/` copy had 0 rows. |
| D-08 | `chrono` dependency | SRS stack list (Axum/Tokio/SQLx/…) — no date library | added `chrono = "0.4"` for host-local "today" (A-09). Reason: a hand-rolled civil-date algorithm was tried first and failed leap-year checks; chrono is maintained, minimal, and beginner-readable. Impact: one extra dependency; no API changes. |
| D-09 | `thiserror` not used | stack list mentions "Thiserror when useful" | error handling uses a plain `AppError` enum + `From<sqlx::Error>` + `IntoResponse` — thiserror's `#[error]` messages did not fit the variants' shapes, and the project needs no `std::error::Error` impls. Impact: dependency removed from Cargo.toml; error behavior identical to spec. |
| D-10 | Phase 1 CSS token order | UI-020 dark default | the Phase 1 `index.css` defined `.dark` **before** `:root`, so light tokens silently won even in dark mode. Fixed by reordering the blocks (no design change; both themes now resolve correctly). |
| D-11 | Frontend test runner | brief §11 "run configured frontend tests" | no frontend test runner (Vitest/Jest) was configured in Phase 1 and adding one is out of Phase 2 scope; frontend verification = `tsc --noEmit` + production build + manual browser smoke tests (create/edit/delete projects & tasks, theme persistence across reload + backend restart, screenshots in `docs/screenshots/phase2/`). Resolved in Phase 3 (Vitest + RTL + user-event, `npm test`). |

### Phase 3 decisions (recorded per the Phase 3 brief §15)

| # | Deviation | Frozen docs / brief expected | Phase 3 decision + impact |
|---|---|---|---|
| D-12 | Dashboard route | dashboard reachable at `/` only (index route) | unknown URLs (e.g. `/dashboard`) now redirect to the index (`<Route path="*" element={<Navigate to="/" replace />} />`). Without it the React tree rendered an empty page and the whole app shell unmounted on any unmatched URL. No route names or API changes. |
| D-13 | Attachment type allow-list | `API_SPECIFICATION.md` (API-015) limits uploads to screenshots/documents; no config table exists | 13-extension allow-list (`validate::ALLOWED_EXTENSIONS`: png/jpg/jpeg/gif/webp/pdf/md/txt/csv/xlsx/docx/pptx/zip); the stored MIME type is derived from the (validated) extension, never from the client header; size ≤ 25 MB (API-001). The client filename is sanitized metadata only — storage path is always `<task_id>/<uuid>` under `data/attachments/`. |
| D-14 | Orphan-attachment reconciliation | `DATABASE_DESIGN.md` describes the quarantine layout only | `db::reconcile_orphan_attachments` runs at startup: files in `<task_id>/` folders without a DB row are moved to `orphan-quarantine/<file>-<unix_ts>` (log + continue; never fatal, never deletes data). Covers the "DB insert failed after file write" window. |

### Phase 4 decisions (recorded per the Phase 4 brief §15)

| # | Deviation | Frozen docs / brief expected | Phase 4 decision + impact |
|---|---|---|---|
| D-15 | Report filters | brief §3A lists Project / Task Status filters, but the frozen API-022…024 + FR-010 define only the `from`/`to` date range | follow the frozen contract: the exports and the Reports page take only `from`/`to` (presets per UI-018). Project/status filters are **not** implemented — adding them would change the frozen API; recorded here and deferred to owner approval. |
| D-16 | XLSX sheet layout | brief §5 asks for 4 worksheets (Summary / Projects / Tasks / Work Logs); frozen API-023 specifies 3 (Summary + Tasks project-grouped + Work Logs) | follow the frozen spec: 3 sheets; project data lives on the Summary sheet (per-project minutes) and as a leading column on the Tasks sheet. Brief's 4-sheet layout pending owner approval. |
| D-17 | Report preview endpoint | the frozen API has no JSON summary endpoint (exports are files) | added `GET /api/reports/summary` (same range rules as API-022, returns the shared `ReportData` JSON) so the Reports page can show an authoritative preview (brief §8). New endpoint, additive only — existing endpoints unchanged. |
| D-18 | `PUT /api/tasks/:id` partial updates | API-011 body shape sends the full task object; the UI's edit dialog (Phase 2) also sends the full object, so the original "missing = default" semantics were invisible | `TaskUpdate.status` now defaults to empty = "no change", and absent optional fields fall back to the stored values (a partial update like `{"status": "COMPLETED"}` no longer blanks `title`/`git_branch`/dates/commit hash). Behavior is identical for full-object requests (every UI dialog + all existing tests send complete bodies); only explicit partial bodies change. Documented in the handler; no API shape change. |
| D-19 | PDF/XLSX dependencies | ADR-005/006 marked both `pending evaluation` ("compatibility check at Phase 5 entry") | evaluated now (Phase 4 owns the export feature): `rust_xlsxwriter 0.105` (feature `chrono` for real date cells) + `printpdf 0.13` (base-14 Helvetica, no font files, pure Rust, no external processes — NFR-013 satisfied). Both compile clean and pass the export tests; no fallback trigger (OQ-007 stays closed with PDF shipped). |

Frozen requirements are otherwise unchanged; Git remains reference-only (no execution).

## Final approved technology stack

| Layer | Approved choice |
|---|---|
| Frontend | React + TypeScript + Vite, Tailwind CSS + shadcn/ui, TanStack Query, React Router, React Hook Form + Zod, Recharts, Lucide Icons (feature-based modules; no Redux, no Next.js — ADR-001/008) |
| Backend | Rust + Axum + Tokio + SQLx + Serde + Thiserror; Tower (CORS/static/tracing); Tracing |
| Storage | SQLite (WAL) + local filesystem (attachments, data, logs) |
| Export | Markdown (dependency-free), `rust_xlsxwriter` (XLSX), `printpdf` preferred for PDF with MD+XLSX-only fallback (ADR-005/006, pending Phase 1 evaluation) |
| Git | **None — no Git execution of any kind.** Git branch/commit are manually entered reference fields on tasks: `git_branch` 1–100 chars (trim), `commit_hash` strict hex `[0-9a-fA-F]{1,64}` (trim, OQ-017 resolved/ADR-014; ADR-013) |
| Mode | Local-first, single-user, dark theme default, desktop + tablet, no auth, no cloud sync |

## Documents

| Document | Purpose |
|---|---|
| [PRD](docs/PRD.md) | Product scope, users, functional requirement IDs, constraints, assumptions |
| [SRS](docs/SRS.md) | Detailed functional (FR) and non-functional (NFR) requirements with rules |
| [System Architecture](docs/SYSTEM_ARCHITECTURE.md) | Overall architecture, layers, frontend–backend integration, sequence diagrams |
| [Frontend Architecture](docs/FRONTEND_ARCHITECTURE.md) | React/TypeScript module structure and strategy |
| [Backend Architecture](docs/BACKEND_ARCHITECTURE.md) | Rust/Axum module structure and layer responsibilities |
| [Database Design](docs/DATABASE_DESIGN.md) | SQLite schema (DB-xxx), ERD, indexes, migrations, backup/restore |
| [API Specification](docs/API_SPECIFICATION.md) | REST contract (API-xxx): endpoints, payloads, status codes, error model |
| [User Workflows](docs/USER_WORKFLOWS.md) | The required user journeys (10 after the v1.2 Git removal) with flows |
| [UI/UX Specification](docs/UI_UX_SPECIFICATION.md) | Layout, components, states, responsive and dark-theme rules (UI-xxx) |
| [Acceptance Criteria](docs/ACCEPTANCE_CRITERIA.md) | AC-xxx Given/When/Then criteria and the traceability matrix |
| [Test Strategy](docs/TEST_STRATEGY.md) | Test layers, TC-xxx test case registry, tooling (planned, not executed) |
| [Security and Risk](docs/SECURITY_AND_RISK.md) | Security controls, edge cases, risk register with mitigations |
| [Technical Decisions](docs/TECHNICAL_DECISIONS.md) | ADR-xxx: decisions, alternatives, trade-offs |
| [Roadmap](docs/ROADMAP.md) | Phase 0–6 plan with deliverables and completion criteria |
| [Open Questions](docs/OPEN_QUESTIONS.md) | OQ-xxx: decisions and their resolutions |
| [Rust Beginner Guide](docs/RUST_BEGINNER_GUIDE.md) | Indonesian walkthrough of the actual Phase 1–4 Rust code (18–30 = Phase 2; 31–36 = Phase 3; 37–40 = Phase 4: report dataset + A-06, Markdown/XLSX rendering, printpdf pagination, download responses + integration tests) |
| [Running Services Tutorial](docs/RUNNING_SERVICES_TUTORIAL.md) | Panduan menjalankan/verifikasi/troubleshooting backend & frontend (ID) |
| [Phase 2 screenshots](docs/screenshots/phase2/) | Dashboard (dark + light), Projects, Tasks, Task detail, Settings |
| [Phase 3 screenshots](docs/screenshots/phase3/) | Task detail with Work log + Attachments; Dashboard with work-log summary |
| [Phase 4 screenshots](docs/screenshots/phase4/) | Reports page with presets, preview and export buttons |

## Reading order

1. `PRD.md` → `SRS.md` (what and why)
2. `SYSTEM_ARCHITECTURE.md` → `FRONTEND_ARCHITECTURE.md` / `BACKEND_ARCHITECTURE.md` → `DATABASE_DESIGN.md` → `API_SPECIFICATION.md` (how)
3. `USER_WORKFLOWS.md` → `UI_UX_SPECIFICATION.md` (user experience)
4. `ACCEPTANCE_CRITERIA.md` → `TEST_STRATEGY.md` → `SECURITY_AND_RISK.md` (verification)
5. `TECHNICAL_DECISIONS.md` → `ROADMAP.md` → `OPEN_QUESTIONS.md` (governance)

## ID conventions

`FR-xxx` functional requirements, `NFR-xxx` non-functional, `API-xxx` endpoints, `DB-xxx` table requirements, `UI-xxx` UI requirements, `AC-xxx` acceptance criteria, `TC-xxx` test cases, `ADR-xxx` architecture decisions, `OQ-xxx` open questions. IDs are unique across the package; traceability is maintained in `ACCEPTANCE_CRITERIA.md`.

## Baseline freeze record

- **Status:** `BASELINE APPROVED FOR IMPLEMENTATION`
- **Baseline version:** v1.1 (docs package includes the v1.2 requirement change: Git integration removed, Git Branch Reference fields, ADR-013)
- **Frozen:** 2026-12-03 (WIB)
- **Resolution recorded:** OQ-017 → strict hexadecimal commit hash (`[0-9a-fA-F]{1,64}` after trimming; short/uppercase allowed; non-hex or >64 → 422; blank = NULL; no existence check, no repository access) — see `TECHNICAL_DECISIONS.md` ADR-014.
- **Verification (2026-12-03):** `verify_docs.py` with registries FR/AC/TC/API/OQ/ADR → **CLEAN** (all cross-referenced IDs resolve; zero implementation files; no stale-project tokens). Stale-token greps for active Git-integration terms (`GET /api/git`, `GitService`, `GitRunner`, `git.rs`, `GIT_OK`, `git_commit_limit`, `git_executable`) → matches only in _DELETED_/removal notes. Strict-hex rule text consistent across SRS FR-003/FR-008, DATABASE_DESIGN, API-009/011, ACCEPTANCE AC-014/015/016, TEST TC-08/18/19/20, UI-016, ADR-014.
- **Open questions:** OQ-017 closed; OQ-012 closed (deleted with Git integration); OQ-001…OQ-011 and OQ-013…OQ-016 remain with their documented proceed-with defaults (non-blocking per gate rule in `ROADMAP.md`).
- **Implementation:** Phase 1 (Project Foundation) was approved on 2026-12-03 and completed the same day. Phase 2 (Core Management + Theme Settings) was approved and completed on 2026-12-03 (deviations D-07…D-11). Phase 3 (Work Log + Attachments + frontend automated tests) was approved and completed on 2026-12-03 (deviations D-12…D-14; verification: `cargo fmt --check` + `cargo clippy` + `cargo test` (32 tests) + `npm test` (17 Vitest tests) + `npm run build` + browser smoke of the work-log/attachment/dashboard flows). Phase 4 (Reporting & Export: Markdown/XLSX/PDF + Reports page) was approved and completed on 2026-12-03 (deviations D-15…D-19; verification: `cargo fmt --check` + `cargo clippy --all-targets` (0 warnings) + `cargo test` (45 backend tests incl. 13 report tests) + `npm test` (26 Vitest tests) + `npm run build` + browser smoke with the exported files opened and inspected). Phase 5 starts only on explicit owner approval.
