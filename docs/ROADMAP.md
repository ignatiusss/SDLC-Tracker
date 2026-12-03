# Roadmap — Personal SDLC Tracker

**Purpose:** Proposed delivery phases (planning only — nothing has been started). Each phase lists deliverables, dependencies, risks, and completion criteria.
**Related:** `TECHNICAL_DECISIONS.md`, `OPEN_QUESTIONS.md`, `TEST_STRATEGY.md`.

**Gate rule:** no phase starts until its dependencies are done and blocking OQs are answered. Phase 0 is complete when this documentation package is approved.

| Phase | Goal | Dependencies | Key risks |
|---|---|---|---|
| 0 | Documentation & architecture (this package) | — | Open questions left ambiguous (R-06) |
| 1 | Project foundation | 0 | Library compatibility surprises |
| 2 | Core management (projects, tasks, dashboard) | 1 | — |
| 3 | Work tracking (logs, attachments) | 2 | Upload edge cases |
| 4 | Git branch reference (manual fields, display, report content) | 3 | Manual-input errors in reports |
| 5 | Reporting (MD, XLSX, PDF) | 3, 4 | PDF library viability (R-03) |
| 6 | Quality & release | 4, 5 | Test-coverage gaps at the end |

## Phase 0 — Documentation and Architecture
**Deliverables:** the 15 documents in `docs/` + root `README.md` (this package).
**Completion criteria:** master brief §18 validation checklist green; OQs answered or explicitly deferred by the user; sign-off to start Phase 1.

## Phase 1 — Project Foundation
**Deliverables:**
- `backend/` Cargo project: config module, tracing setup, SQLite open + pragmas + migrations runner, `0001_init.sql`, AppError + envelope, `GET /api/config`, static-serving skeleton, graceful shutdown.
- `frontend/` Vite + React + TS + Tailwind + shadcn scaffold: AppShell (UI-001), routing table, apiClient + error envelope typing, theme tokens (dark default).
- Dependency pins recorded; `cargo clippy`/`fmt` and `tsc --noEmit` green.
**Risks:** ADR-005/006 library evaluation must be scheduled *inside* this phase's budget (not deferred to Phase 5) so Phase 5 is pure implementation. **Mitigation:** evaluation task at Phase 1 exit.
**Completion criteria:** fresh clone → `cargo run` starts an empty-DB server; SPA shell renders at both dev and static modes; API-001 returns correct config; AC-021/AC-022 baseline (restart persistence) holds for the empty DB.

## Phase 2 — Core Management
**Deliverables:** Projects module (API-003…007 + UI), Tasks module (API-008…012 + UI incl. lifecycle-validated quick actions, progress), Dashboard (API-002 + KPI cards + weekly chart + recent activities).
**Risks:** lifecycle rule bugs → covered by TC-06/TC-07 before UI wiring.
**Completion criteria:** AC-001…AC-009 pass (API tests + manual UI pass); dashboard numbers match SQL spot-checks on seeded data.

## Phase 3 — Work Tracking
**Deliverables:** Work logs (API-013…016, task detail tab, period totals), Attachments (API-017…020, upload widget, download/delete, orphan reconciliation + storage-info API-027).
**Risks:** upload boundary cases (E-10, E-11; tests TC-14…TC-17, TC-35); reconciliation races with a running app (design: reconciliation only at startup + after deletes; documented).
**Completion criteria:** AC-010…AC-013, TC-14…TC-17, TC-35 pass.

## Phase 4 — Git Branch Reference (v1.2: replaces Git integration)
**Deliverables:** task form fields (`git_branch`, `commit_hash`) with validation (SRS FR-008), task detail display (UI-016), reference updates on task edit; report inclusion of both fields (content parity across MD/XLSX/PDF, FR-010); Git inspection module removed from the API surface (API-021 deleted, `integrations/git.rs` and GitService never built).
**Risks:** user-entered reference data flows into manager-facing reports — mitigation: commit hash strict-hex validated at entry (ADR-014/OQ-017 resolved); branch remains free text, displayed as-is (E-20).
**Completion criteria:** AC-014…AC-016 pass; TC-18/19/20/22 green; no-process audit gate (TC-21) green.

## Phase 5 — Reporting
**Deliverables:** ReportService (inclusion rule A-06, grouping/sort per SRS FR-010), `export/markdown.rs` (dependency-free), `export/excel.rs`, `export/pdf.rs` (per ADR-006 outcome), API-022…024, Reports page with presets + Markdown preview (UI-018/019).
**Risks:** R-03. **Fallback decision point:** if neither PDF crate is viable, ship MD+XLSX only and log the deferral (OQ-007 outcome).
**Completion criteria:** AC-017…AC-019, TC-23…TC-25 pass; NFR-001 report timings (AC-024) measured on the load dataset.

## Phase 6 — Quality and Release
**Deliverables:** full TC registry green (incl. Playwright E2E for workflows 2/3/5/6/7, offline job TC-32), Settings page complete (UI-022), backup/restore procedure shipped in-app or documented (OQ-009 outcome), performance gate AC-024, final user docs (launcher, backup guide, troubleshooting), release artifact per chosen packaging (OQ-015).
**Risks:** late test-coverage gaps → the TC registry is the checklist; nothing exits Phase 6 with a TC marked "deferred" without user sign-off.
**Completion criteria:** every TC in `TEST_STRATEGY.md` executed and green (or user-approved deferral recorded), NFR-001…NFR-014 all verified, release runs from a clean machine.
