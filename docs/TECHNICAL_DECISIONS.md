# Technical Decisions — Personal SDLC Tracker

**Purpose:** ADR registry: decisions, alternatives, trade-offs. Library compatibility is *documented, not verified by testing* (no implementation has occurred).
**Related:** `PRD.md` §3, `BACKEND_ARCHITECTURE.md`, `OPEN_QUESTIONS.md`.

## Decision registry

| ADR | Decision | Status |
|---|---|---|
| ADR-001 | React + Vite + TypeScript frontend (no Next.js/SSR; no Redux) | Approved (baseline) |
| ADR-002 | SQLite as sole datastore | Approved (baseline) |
| ADR-003 | SQLx over rsqlite/Diesel | Recommended |
| ADR-004 | _DELETED (v1.2)_ — Git CLI over libgit2 (Git integration removed; superseded by ADR-013) | Deleted |
| ADR-005 | rust_xlsxwriter for XLSX | Recommended (pending evaluation) |
| ADR-006 | PDF: printpdf preferred over genpdf | Recommended (pending evaluation, OQ-007) |
| ADR-007 | Axum built-in multipart, `multer` as fallback | Recommended |
| ADR-008 | TanStack Query instead of Redux | Approved (baseline) |
| ADR-009 | Settings as key→JSON `application_settings` rows | Recommended |
| ADR-010 | Timestamps stored as ISO-8601 UTC TEXT | Recommended |
| ADR-011 | `VACUUM INTO` as the backup mechanism | Recommended |
| ADR-012 | Frontend served by backend static layer in production | Recommended |
| ADR-013 | Git reference as plain text task fields; no Git execution (v1.2 requirement change) | Approved |
| ADR-014 | Commit hash strict-hex validation (OQ-017 resolved, v1.1 baseline freeze) | Approved |

## ADR details

### ADR-001 — Frontend framework
**Decision:** React 18/19 + Vite + TypeScript + Tailwind + shadcn/ui. No Next.js (no SSR/SEO need: local app), no Redux (TanStack Query owns server state; a state library would duplicate its cache — explicitly out of scope per baseline).
**Trade-off:** larger bundle than vanilla; acceptable for a daily-driver local tool; shadcn/ui keeps component count low and theme tokens in one place (UI-020).

### ADR-002 — Storage engine
**Decision:** SQLite (WAL). **Alternatives:** DuckDB (analytics-oriented, wrong fit), Postgres (server process, contradicts local-first, no benefit for single user).
**Trade-off:** single-writer; we accept it (NFR-003) and design around it (busy timeout, pool size 1).

### ADR-003 — SQLx
**Decision:** SQLx with compile-time-checked queries via `sqlx::query!` where possible, falling back to `query_as` for the handful of dynamic filters (task list). **Alternatives:** rsqlite (direct bindings, more manual), Diesel (heavy macros, slow compile).
**Trade-off:** dynamic WHERE clauses need careful construction (SQLx supports `query_builder`); documented in backend dev notes, not here.

### ADR-004 — Git integration: CLI, not libgit2
**DELETED (v1.2 requirement change):** Git integration was removed entirely; this decision no longer applies. Superseded by ADR-013.
_Original decision (historical):_ shell out to `git` for read-only commands through a single allow-list command builder; alternative was `git2` (libgit2).

### ADR-013 — Git as reference-only text fields (v1.2 requirement change)
**Decision:** the application does not connect to Git repositories and executes no Git commands (no CLI, no libgit2, no `local_repo_path` configuration, no repository inspection API). Tasks carry `git_branch` and `commit_hash` as manually entered text; they are displayed in the task detail and included in all three report formats (SRS FR-008/FR-010).
**Alternatives:** read-only Git CLI inspection (the previous ADR-004 design — rejected by the v1.2 change), libgit2 (never adopted), live remote branch/commit status (out of scope: needs network/credentials).
**Trade-offs:** no live repository data — reports reflect what the user recorded; the commit hash is strict-hex validated (ADR-014) but the branch remains free reference text, so branch typos flow into reports (mitigation: display as-is, E-20). Removes a whole integration surface (subprocess timeouts, repo-state edge cases E-01…E-04/E-19, R-02 old) and makes the no-process invariant trivially auditable (NFR-013, TC-21/TC-30).

### ADR-014 — Commit hash strict-hex validation (OQ-017 resolved; baseline freeze)
**Decision:** `commit_hash` is validated as strict hexadecimal: 1–64 characters of `[0-9a-fA-F]` after trimming leading/trailing whitespace; short hashes allowed (SHA-1 full = 40, SHA-256 full = 64); non-hex or >64 chars → 422 `VALIDATION_ERROR`; blank/omitted = NULL. No existence check; no repository access; no Git command; the value is manually entered reference data only (SRS FR-008, OQ-017 RESOLVED).
**Alternatives rejected:** free text 1–64 (the pre-resolution "proceed-with" default — rejected by the owner), hex-only 40-or-64 full lengths (rejected: short hashes are legitimate Git references and remain valid), hex with existence verification against a repository (rejected: contradicts the no-Git-execution decision, ADR-013).
**Rationale:** strict hex rejects obvious typos (`abc-123`, `commit123`) at entry time while keeping short hashes usable; trimming handles pasted values with stray spaces; both client and server enforce the identical rule, server authoritative (NFR-005).

### ADR-005 — XLSX export
**Decision:** `rust_xlsxwriter` (writes real .xlsx, no Excel needed). **Alternatives:** CSV only (not acceptable — manager-facing deliverable), `calamine` (read-only, unusable for writing).
**Status:** compatibility check at Phase 5 entry: MSRV, license, maintenance cadence; no claim of testing made here.

### ADR-006 — PDF export
**Decision:** `printpdf` preferred: low-level but maintained enough, pure-Rust, no system deps. **Alternative:** `genpdf` (older activity). **Fallback:** if both fail evaluation at Phase 5, ship v1.1 with Markdown+XLSX and defer PDF (scope call, OQ-007).
**Trade-off:** PDF layout is hand-rolled pagination (tables with page-break rules in `export/pdf.rs`); acceptable complexity, no native PDF toolchain.

### ADR-007 — Multipart uploads
**Decision:** Axum's `Multipart` (0.8 includes it) with `multer` only if its limits are insufficient for the 25 MB streaming cap. Single-file upload; no directory upload.

### ADR-009 — Settings storage
**Decision:** `application_settings(key PK, value JSON TEXT)` over a table-per-setting or TOML file. **Rationale:** one place, upserts, trivially versioned; keys are a closed set in v1.1 (unknown → 422) so no schema migration per new preference.

### ADR-010 — Time representation
**Decision:** UTC ISO-8601 TEXT timestamps; `YYYY-MM-DD` calendar dates for business dates; "today" computed from host local tz for overdue/weekly windows (A-09, OQ-011). **Rejected:** storing local-naive datetimes (ambiguous across tz changes).

### ADR-011 — Backup
**Decision:** `VACUUM INTO` (SQLite ≥ 3.27) for consistent hot snapshots + attachment dir copy. **Rejected:** `sqlite3 .backup` CLI dependency; raw file copy while WAL is live (unsafe).

### ADR-012 — Deployment shape
**Decision:** one Rust process: API + built frontend static files (Tower fs). **Rejected:** separate host for the SPA (second process to run; same-machine anyway). Dev keeps Vite on :5173 + backend :8080 with CORS.

## Non-decisions (deliberately open)

- Exact crate versions: pinned at Phase 1 start, recorded in `Cargo.lock` + `package.json` (not documentation).
- Packaging (`.deb`/`.dmg`/launcher script): Phase 6 concern, open until then (OQ-015).
- E2E test runner specifics beyond the Playwright choice (headless mode details) — implementation detail, not an open question.
