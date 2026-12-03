# Design and Development of a Local-First Personal Software Development Lifecycle Tracking System Using Rust and React with a Human-in-the-Loop AI-Assisted Software Development Approach

**Project:** SDLC Learning Lab (application: Personal SDLC Tracker) — `project-root/`
**Baseline:** Frozen v1.1 documentation package (`docs/`, frozen 2026-12-03) plus the v1.2 Git-reference-only requirement change
**Methodology:** Design Science Research (DSR) with iterative development (DSRM process model [1][2])
**Companion record:** Deviations `D-01`…`D-19` in the root [`README.md`](../../README.md)

> **Status note.** This document describes the actual development process of the
> system: which phases ran, which gates were executed, and which claims the
> evidence supports. Statements of *implemented fact* (code, tests, verified
> artifacts) are kept distinct from *methodology concepts* (the DSR framing,
> the AI-assisted workflow model) throughout. No usability study, user survey,
> or performance benchmark was conducted; those are listed in Chapter 10 as
> explicitly not performed.

---

## Table of Contents

1. [Chapter 01 — Introduction](#chapter-01--introduction)
2. [Chapter 02 — Problem Identification and Motivation](#chapter-02--problem-identification-and-motivation)
3. [Chapter 03 — Research Objectives and Requirements](#chapter-03--research-objectives-and-requirements)
4. [Chapter 04 — Literature Review](#chapter-04--literature-review)
5. [Chapter 05 — Research Methodology](#chapter-05--research-methodology)
6. [Chapter 06 — System Architecture and Design](#chapter-06--system-architecture-and-design)
7. [Chapter 07 — Technology Selection and Justification](#chapter-07--technology-selection-and-justification)
8. [Chapter 08 — AI-Assisted Software Development Approach](#chapter-08--ai-assisted-software-development-approach)
9. [Chapter 09 — System Implementation](#chapter-09--system-implementation)
10. [Chapter 10 — Testing and Evaluation](#chapter-10--testing-and-evaluation)
11. [Chapter 11 — Limitations and Future Work](#chapter-11--limitations-and-future-work)
12. [Chapter 12 — Conclusion](#chapter-12--conclusion)
13. [References](#references)
14. [Technology Documentation (official sources)](#technology-documentation-official-sources)

---

## Chapter 01 — Introduction

### 1.1 Background

Individual software developers routinely manage their own lightweight
software development lifecycle (SDLC): task intake, status tracking, time
logging, documentation links, and periodic reporting to a manager. The
dominant tracking tools on the market — issue trackers, project-management
SaaS platforms — assume multi-user teams, organizational accounts, cloud
storage, and subscription economics. They do not fit a single developer who
wants honest, local, offline-capable records of their own work and reports
they can hand to a manager, without creating an account or placing personal
work data on a third-party service.

The Personal SDLC Tracker is a local-first, single-user web application that
closes that gap. It is a React single-page application (SPA) paired with a
Rust REST backend and an embedded SQLite database (WAL mode) plus local
filesystem attachments. The application binds exclusively to the loopback
address (`127.0.0.1:3000`), has no authentication, no cloud dependency, and
executes no external processes. Its delivered scope: project and task
management with a validated lifecycle, work logging, secure file
attachments, a computed dashboard, dark/light theme persistence, and
server-rendered activity reports in Markdown, XLSX, and PDF.

### 1.2 Research character and contribution

This document is the communication artifact (the sixth DSRM activity [2]) of
a Design Science Research effort: it records *how* the artifact was
designed, built, demonstrated, and evaluated, and situates that artifact
within the design science, local-first, and AI-assisted-development
literature (Chapter 04). Its contributions are:

- a concrete, fully documented instantiation of DSRM on a small,
  real single-user system with a frozen requirements baseline and a
  deviation register (Chapters 03, 05, 09);
- an evidence-based architecture and technology decision record
  (ADR registry plus 19 recorded deviations) for a Rust/React/SQLite
  local-first tool (Chapters 06–07);
- a faithful description of a human-in-the-loop AI-assisted development
  process that was actually used, including its limits (Chapter 08);
- an explicit, honest evaluation record: which gates were run and passed,
  and which evaluations were *not* performed (Chapter 10).

### 1.3 Document structure

Chapters 02–05 map the six DSRM activities to this project (methodology,
Chapters 05). Chapters 06–09 describe the artifact: architecture,
technology decisions, AI-assisted process, and implementation. Chapter 10
reports the evidence. Chapters 11–12 record limits, future work, and
conclusions. The frozen v1.1 requirements baseline and its v1.2 amendment
are in [`docs/SRS.md`](../SRS.md), [`docs/PRD.md`](../PRD.md) and the
rest of the [`docs/`](../) package; deviations are registered in the root
[`README.md`](../../README.md).

---

## Chapter 02 — Problem Identification and Motivation

*(DSRM activity 1 [1][2].)*

### 2.1 Personal work does not fit corporate trackers

An individual developer's SDLC is structurally different from a team's:

- **Ownership.** There is exactly one operator. No permissions model, no
  assignment workflow, no notifications to others, no audit trail of
  "who approved what" — features that in a SaaS tool become overhead.
- **Reporting asymmetry.** The developer produces records; the *recipient*
  (a manager) only reads exported reports. The tool must therefore make
  exports first-class (structured, formatted, self-contained), which most
  lightweight trackers under-serve.
- **Honest granularity.** Per-task work-log minutes, blockers, result
  summaries, and linked evidence (screenshots, PDFs) are the substance of
  personal records; corporate trackers optimize for issue state, not for
  effort accounting.

### 2.2 The local-first gap

Cloud-bound trackers force three costs onto a single user: an account and
subscription, a privacy surface for personal work data (task titles,
durations, links, attached files), and an offline/ownership limitation —
the data lives on someone else's infrastructure. The local-first literature
[4][5] frames the alternative: software in which the user's own device is
the authoritative store and the application is fully functional without a
network. This project adopts a deliberately narrow slice of that idea —
single-machine, single-user, no synchronization — because for one human
operator the benefits (privacy, offline use, data ownership, zero
operational infrastructure) do not require multi-device conflict
resolution [4].

### 2.3 Motivation summary

The problem, as identified and motivating this DSR effort: *a developer
lacking a tool that records their own SDLC (tasks, time, evidence, reports)
on their own machine, without accounts, cloud services, or third-party
data exposure, while remaining professional enough to export for a manager.*
The motivation is twofold: practical (the gap above) and educational
(the codebase is deliberately written and documented as a Rust learning
resource; see [`docs/RUST_BEGINNER_GUIDE.md`](../RUST_BEGINNER_GUIDE.md)).

---

## Chapter 03 — Research Objectives and Requirements

*(DSRM activity 2 — definition of the objectives for a solution [2].)*

### 3.1 Objectives

| Objective | Means |
|---|---|
| O-1 Deliver a working, verified local-first tracker | Iterative phases 1–4 (Chapter 09) against the frozen baseline |
| O-2 Keep every requirement deviation visible and reversible | Deviation register `D-01`…`D-19` in the root [`README.md`](../../README.md); frozen docs unchanged |
| O-3 Make the system beginner-readable Rust | Flat module layout, small functions, explicit `Result`/`?` propagation (deviation D-04) |
| O-4 Make reports authoritative | Server-side rendering of Markdown/XLSX/PDF; the UI never computes report data |
| O-5 Document the whole process for reuse | This package + the docs/ baseline + screenshots in `docs/screenshots/` |

### 3.2 Requirements baseline

Objectives are pinned to the frozen v1.1 documentation baseline
([`docs/PRD.md`](../PRD.md), [`docs/SRS.md`](../SRS.md)) — 13 functional
requirements and 14 non-functional requirements — with a v1.2 amendment
(FR-009 deleted; Git integration replaced by inert reference fields).
The requirements exercised by the delivered system:

**Functional requirements** (from [`docs/SRS.md`](../SRS.md) §2):

| ID | Requirement |
|---|---|
| FR-001 | Dashboard: KPIs, status/priority counts, overdue, 7-day activity series, recent activities, project overview |
| FR-002 | Project CRUD + search/filter; delete blocked (409) while tasks exist |
| FR-003 | Task CRUD, auto `T-NNNN` numbering, 6-state lifecycle with server-enforced transitions, COMPLETED auto-rules |
| FR-004 | Task search, sort, filter, pagination |
| FR-005 | Work logs per task (add/edit/delete, immutable task association, same-day duplicates allowed) |
| FR-006 | Duration totals per task and per reporting period |
| FR-007 | Attachments: multipart upload, 13-extension allow-list, 25 MB cap, 20 per task, UUID storage keys, orphan reconciliation |
| FR-008 | Git branch/commit reference fields — inert manual text; no repository access, no Git execution (v1.2) |
| FR-009 | *(deleted in v1.2; ID retained for traceability)* |
| FR-010 | Report generation: daily/weekly/monthly/custom (≤ 370-day span) in Markdown, XLSX, PDF with defined inclusion rule and content |
| FR-011 | Settings: `theme` (default `dark`), `default_report_format` (default `pdf`), storage info |
| FR-012 | Persistence and automatic startup migrations |
| FR-013 | Backup/restore procedure (`VACUUM INTO` + attachment copy) |

**Non-functional requirements** (from [`docs/SRS.md`](../SRS.md) §3):
NFR-001 (performance targets), NFR-002 (local-first: zero external network
calls at runtime), NFR-003 (data integrity, single-writer), NFR-004
(local security: loopback bind, CORS restriction, upload allow-list),
NFR-005 (server-authoritative input validation → 422 with field details),
NFR-006 (consistent error envelope; no panic into request path), NFR-007
(maintainability: clippy/fmt clean), NFR-008 (backup/restore without data
loss), NFR-009 (forward-only migrations), NFR-010 (structured logging),
NFR-011 (responsive at 768/1280 px), NFR-012 (file storage safety),
NFR-013 (no external process execution of any kind), NFR-014 (graceful
shutdown, WAL checkpoint).

Where implementation diverged from the baseline, the divergence was
recorded as a deviation rather than silently applied (Chapter 07); the
requirements themselves stayed frozen throughout.

---

## Chapter 04 — Literature Review

### 4.1 Design science research

Design science (DS) treats knowledge as produced by *building and
evaluating artifacts* rather than only by explaining observed phenomena.
Hevner, March, Park and Ram [1] describe the design science paradigm for
information systems: design and development of innovative artifacts,
demonstration of use, and evaluation, with a mental model that "knowledge
and understanding of a problem domain and its solution are achieved in the
building and application of the designed artifact." van Aken [3] grounds
the paradigm in management research: the goal is field-tested, grounded
technological rules.

Peffers, Tuunanen, Rothenberger and Chatterjee [2] formalized the
*Design Science Research Methodology* (DSRM): a six-activity process —
(1) problem identification and motivation, (2) definition of the
objectives for a solution, (3) design and development, (4) demonstration,
(5) evaluation, and (6) communication — with corresponding principles,
practices, and procedures. This project follows the DSRM six-activity
process (the mapping is in Chapter 05); the framing here uses that
process model rather than a single generic "design-research" label.

*Methodology note:* the DSRM activities are also the structure of this
document (Chapters 02, 03, 05, 06–09, 10, and this document itself).

### 4.2 SDLC and lifecycle models

Software engineering textbooks formalize the lifecycle as a sequence of
process phases — requirements, design, implementation, verification,
maintenance — instantiated in waterfall, incremental, and agile
frameworks [6]. The ISTQB standard glossary [11] defines the SDLC and its
agile instantiations in comparable terms. The tracker itself embeds a
*task-level* lifecycle (six statuses with server-enforced legal
transitions, SRS FR-003) — a miniature of the project-level lifecycle
models in [6], applied to single developer tasks. The project's own
*development* process (documented baseline first, then iterative
phases with explicit gates) follows an incremental model: each phase
delivered a vertical slice, with requirements frozen up front.

### 4.3 Local-first software

Kleppmann, Wiggins, van Hardenberg and McGranaghan [4] propose
local-first software: the user's device holds the authoritative data, the
application works offline, and ownership, privacy, and long-term
preservation are design goals; a revised version of the article was
published in 2022. Kleppmann's monograph [5] supplies the supporting data
systems background (reliability, storage, transactions) that informs
choices such as SQLite with WAL, single-writer discipline, and
forward-only migrations (NFR-002…NFR-003, NFR-009). The scope of [4]
includes multi-device collaboration via CRDTs; this project deliberately
stops before that territory (single machine, no sync), which is a valid
narrowing rather than a contradiction of local-first principles [4].

### 4.4 Human-in-the-loop AI-assisted development

The AI-assisted process of this project sits within a broader research
context:

- **Code generation capability.** Chen et al. [7] showed that
  large language models fine-tuned on code produce functionally correct
  programs from natural-language specifications on HumanEval, the result
  that made "AI pair programmers" practical.
- **Bounded capability on real repositories.** Jimenez et al. [8]
  (SWE-bench) found that state-of-the-art models resolve only a small
  fraction of real-world GitHub issues in real codebases — strong
  evidence that human review, targeted verification, and human
  responsibility remain essential when models operate on real projects.
- **Productivity effect with human oversight.** Peng et al. [9] reported
  that developers using an AI pair programmer completed a task ~56%
  faster than a control group in a controlled experiment — consistent
  with using AI assistance as an accelerator that a human directs and
  checks, not as an autonomous builder.

The human-in-the-loop pattern common to [7]–[9] — a human specifies and
approves; the model assists; automated tests and human review verify —
is exactly the process structure documented for this project in
Chapter 08 (as a *description of process actually used*, per its stated
scope, not a claim about the tools' internals).

### 4.5 Software testing and quality assurance

Myers, Badgett and Sandler [10] present the classic testing discipline:
testing as a process with distinct verification (are we building the
system right?) and validation (are we building the right system?)
activities, structured test levels, and test-case design techniques.
The ISTQB glossary [11] provides the controlled vocabulary (test case,
test level, static/dynamic testing, acceptance testing) used in
`docs/TEST_STRATEGY.md`. This project's executed gates (Chapter 10) —
unit/integration test suites, static analysis (clippy), type checking
(tsc), production builds, and content-level verification of exported
files — correspond to dynamic test levels plus static quality gates in
that vocabulary [10][11].

### 4.6 Position of this work

Gaps this work addresses: (i) a complete, evidence-anchored DSRM
record for a small local-first single-user system (most DSRM papers are
corporate-scale or conceptual); (ii) a deviation-controlled
implementation of a *frozen* requirements baseline; (iii) a candid
separation of implemented facts from methodological framing, including
the boundaries of AI-assisted claims (Chapter 08); and (iv) an explicit
negative evaluation record — what was *not* measured (Chapter 10).

---

## Chapter 05 — Research Methodology

*(DSRM activities: mapping to this project; iterative development.)*

Method: **Design Science Research with the DSRM process model [1][2] and
iterative development.** Each iteration is a numbered phase (1–4) that
ends in a verification gate; deviations from the frozen baseline are
registered (D-01…D-19) rather than absorbed silently. The six DSRM
activities map to *actual* project activities as follows (implemented
facts, not abstractions):

| # | DSRM activity [2] | Actual activity in this project |
|---|---|---|
| 1 | Problem identification & motivation | Personal development work does not fit corporate multi-user trackers; the local-first gap (no accounts, no cloud, offline, data ownership) — the "Why this project" section of the root [`README.md`](../../README.md) and [`docs/PRD.md`](../PRD.md) §§1, 7 |
| 2 | Definition of objectives for a solution | The frozen v1.1 documentation baseline ([`docs/PRD.md`](../PRD.md), [`docs/SRS.md`](../SRS.md), plus the architecture/API/DB/strategy documents in [`docs/`](../)), with FR-001…FR-013 and NFR-001…NFR-014 as the objective set; v1.2 amendment recorded (FR-008/ADR-013/014) |
| 3 | Design & development | Phases 1–4 as executed and recorded: foundation (Phase 1), core management (Phase 2), work tracking + attachments (Phase 3), Git reference fields + reporting/exports (Phase 4) — with deviations D-01…D-19 registered per phase in the root [`README.md`](../../README.md) |
| 4 | Demonstration | The running system on loopback: backend at `http://127.0.0.1:3000`, frontend dev server at port 5173; browser-driven verification of flows (dashboard, task lists, work logs, attachments, reports, theme) with screenshots stored in `docs/screenshots/` (e.g. `docs/screenshots/dashboard-refined-light.png`, `docs/screenshots/phase4/reports-page.png`) |
| 5 | Evaluation | The actual test gates, all executed: 45 backend tests via `cargo test` (including 13 report tests), 26 frontend Vitest/React-Testing-Library tests, `cargo clippy --all-targets` with zero warnings, `cargo fmt --check` clean, `tsc` clean, clean production build, and content-level verification of exported Markdown/XLSX/PDF files (Chapter 10). No usability study, user survey, or performance benchmark was performed — stated in Chapter 10. |
| 6 | Communication | This documentation package: the document, the root [`README.md`](../../README.md), public release artifacts (`CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `LICENSE`), and the per-phase screenshots in `docs/screenshots/` |

**Iteration rule.** No phase started until the previous phase's gate
passed and its deviations were registered; the requirements baseline was
never modified in place (change → v1.2 amendment + ADR + deviation rows).
This matches the "build–test–refine" loop DSRM recommends [2].

---

## Chapter 06 — System Architecture and Design

*(Artifact design; DSRM activity 3, design half.)*

### 6.1 Architecture overview

The system is a two-process local architecture: a browser SPA and a
Rust REST service, with SQLite (WAL) as the system of record and the local
filesystem for attachments. Data flows one way for reads (backend
authoritative); all mutations go through the API. The diagram matches the
architecture recorded in the root [`README.md`](../../README.md):

```mermaid
flowchart LR
  subgraph Browser
    UI[React 18 SPA<br/>TanStack Query + Router]
  end
  subgraph Backend["Rust backend (127.0.0.1:3000)"]
    API[Axum router + handlers<br/>validation · errors · CORS]
    RPT[Reporting module<br/>Markdown / XLSX / PDF]
    DB[(SQLite WAL<br/>data/sdlc-tracker.sqlite)]
    FS[(Attachments<br/>data/attachments/)]
  end
  UI -->|REST JSON / file downloads| API
  API --> DB
  API --> FS
  API --> RPT
  RPT --> DB
```

Design properties:

- **Loopback-only bind** (`127.0.0.1`): no LAN exposure (NFR-004).
- **No external process execution** (NFR-013): no subprocess, no Git;
  the invariant is audit-able by inspection of the backend crate.
- **Single canonical data location**: `data/sdlc-tracker.sqlite` resolved
  from `CARGO_MANIFEST_DIR` (CWD-independent; deviation D-07), with
  `data/attachments/` beside it; `SDLCT_DATA_DIR` overrides both for
  backup/restore workflows.
- **Frontend state discipline**: all server data lives in TanStack Query
  caches; mutations invalidate queries so lists, dashboard and detail
  views stay consistent. Forms mirror backend validation (React Hook
  Form + Zod); the backend remains authoritative (NFR-005).
- **Reporting is server-side**: one `reports` module renders all three
  formats from the same dataset, so exports are authoritative and the UI
  never assembles report content.

### 6.2 Data model (summary)

Schema (frozen in [`docs/DATABASE_DESIGN.md`](../DATABASE_DESIGN.md)):
`projects`, `tasks` (with inert `git_branch`/`commit_hash` reference
fields), `work_logs`, `attachments` (metadata; binary on disk), and
`application_settings` (key → JSON). One migration file
(`backend/migrations/0001_init.sql`) is applied automatically at startup
via SQLx's migrator; connection pragmas set `journal_mode=WAL`,
`foreign_keys=ON`, `busy_timeout=5000`. The application creates the data
directory and database file if missing (`create_if_missing`) and starts
safely on an empty database; settings defaults (`theme=dark`,
`default_report_format=pdf`) live in code, not in the database, so a
fresh install is fully functional without seeding.

### 6.3 Security-relevant design (attachments)

- 13-extension allow-list (`png, jpg, jpeg, gif, webp, pdf, md, txt,
  csv, xlsx, docx, pptx, zip`); MIME type is **derived from the validated
  extension**, never taken from the client-provided `Content-Type`.
- 25 MB cap, 20 attachments per task.
- On-disk names are two-segment UUID keys:
  `data/attachments/<task_id>/<uuid4><ext>` — path traversal is
  structurally impossible; the original filename is metadata only
  (re-sanitized on download).
- Startup orphan reconciliation moves files that have no database row
  into an `orphan-quarantine/` directory (logged, never deleted).

### 6.4 Git reference data (v1.2 decision)

`git_branch` (1–100 chars, `[A-Za-z0-9/._-]`) and `commit_hash`
(strict hex `[0-9a-fA-F]{1,64}` after trimming; blank → NULL) are
*inert validated reference data*: they are stored, displayed, and
exported into reports, but the application connects to no repository and
executes no Git command (ADR-013/014; SRS FR-008, NFR-013).

---

## Chapter 07 — Technology Selection and Justification

Decisions follow the ADR registry in
[`docs/TECHNICAL_DECISIONS.md`](../TECHNICAL_DECISIONS.md) (ADRs-001…
ADR-014, with ADR-004 deleted in v1.2 and superseded by ADR-013) and the
deviation register in the root [`README.md`](../../README.md).
Library compatibility of the export crates was documented at the
baseline and *verified by implementation and testing* in Phase 4
(OQ-007 closed by D-19).

| Decision | Rationale (from the ADR/deviation record) |
|---|---|
| ADR-001 React + Vite + TypeScript SPA (no SSR framework, no Redux) | Local tool: no SEO/SSR need; TanStack Query owns server state, so a global state library would duplicate its cache |
| ADR-002 SQLite (WAL) as sole datastore | No server process (local-first); single-writer accepted and engineered around (busy timeout, pool size 1) |
| ADR-003 SQLx over rsqlite/Diesel | Async, built-in migration runner, compile-time-checkable queries; `query_builder` for dynamic filters |
| ADR-005 `rust_xlsxwriter` for XLSX | Real .xlsx without Excel dependencies; CSV rejected (manager-facing deliverable); verified in Phase 4 (D-19) |
| ADR-006 `printpdf` for PDF | Pure Rust, no native PDF toolchain; alternative (`genpdf`) had older activity; verified in Phase 4 (D-19) |
| ADR-007 Axum built-in multipart | Axum 0.8 ships the `Multipart` extractor; `multer` only as fallback (not needed) |
| ADR-009 Settings as key → JSON rows | One place, upsert semantics, closed key set (unknown key → 422) |
| ADR-010 UTC ISO-8601 TEXT timestamps + `YYYY-MM-DD` dates | Unambiguous storage; "today" computed in host-local time zone (A-09) |
| ADR-011 `VACUUM INTO` backups | Consistent hot snapshots without CLI tool dependencies |
| ADR-013 Git as inert reference text | v1.2 requirement change: removes a whole integration surface (subprocesses, repo-state edge cases) and makes the no-process invariant trivially auditable (NFR-013) |
| ADR-014 Strict-hex commit-hash validation | Rejects obvious typos at entry while keeping short hashes legitimate; identical rule client- and server-side |

**Pinned versions as shipped** (verified against `backend/Cargo.toml`
and `frontend/package.json`): Axum 0.8 (multipart), Tokio 1, SQLx 0.8
(sqlite, runtime-tokio), Serde, Tower-HTTP 0.7 (CORS, trace),
tracing 0.1, chrono 0.4, `rust_xlsxwriter` 0.105 (feature `chrono`),
`printpdf` 0.13; frontend React 18.3, TypeScript ~5.7, Vite 6,
Tailwind 3.4 + shadcn/ui, TanStack Query 5.62, React Router 6.28,
React Hook Form 7.54 + Zod 3.24, Recharts 2.15, Lucide icons,
Vitest 5 + React Testing Library.

**Recorded deviations (D-01…D-19)** — each a deliberate, reasoned
difference between the frozen baseline and the implementation, listed in
full in the root [`README.md`](../../README.md). Summary by phase:

- *Phase 1:* D-01 port `:3000` instead of frozen `:8080`; D-02 database
  file name; D-03 health endpoint; D-04 flat, beginner-friendly backend
  layout; D-05 simple frontend layout; D-06 envelope scope.
- *Phase 2:* D-07 canonical DB path via `CARGO_MANIFEST_DIR`; D-08
  `chrono` dependency; D-09 plain `AppError` enum instead of `thiserror`
  macros; D-10 CSS `.dark` token ordering fix; D-11 no frontend test
  runner in Phase 2 (Vitest landed in Phase 3).
- *Phase 3:* D-12 catch-all route redirect; D-13 attachment allow-list +
  extension-derived MIME + two-segment storage keys; D-14 startup orphan
  quarantine.
- *Phase 4:* D-15 report filters limited to the frozen date range
  (project/status filters deferred — adding them would change the frozen
  API); D-16 XLSX shipped as 3 named sheets (Summary/Tasks/Work Logs) per
  API-023 instead of a 4-sheet draft; D-17 additive
  `GET /api/reports/summary` preview endpoint; D-18 partial-PUT merge
  against stored row (no clobbering); D-19 PDF/XLSX crates evaluated and
  shipped (OQ-007 closed).

---

## Chapter 08 — AI-Assisted Software Development Approach

*(Human-in-the-loop process. Read with care: this chapter distinguishes
**implemented fact** from **methodology concept**.)*

### 8.1 Process actually used (implemented fact)

The development of this project used a human-in-the-loop AI-assisted
pipeline. The tools actually used, in their roles:

- **OpenAI** — model reasoning, analysis, planning and prompt
  assistance during design and implementation briefs.
- **OmniRoute** — model/provider routing and integration layer used to
  reach those model capabilities.
- **Agnes AI** — the configured AI agent/coordinator role in the
  working setup.
- **Hermes** — the coding agent: implementation, file operations,
  test writing, debugging, and verification execution.

The conceptual workflow the project followed:

```mermaid
flowchart LR
  DEV[Developer<br/>requirements, decisions, approval] --> PLAN[AI-assisted planning]
  PLAN --> ROUTE[Model / provider routing]
  ROUTE --> AGENT[Agent execution<br/>implementation, tests, debugging]
  AGENT --> VERIFY[Automated verification<br/>cargo fmt / clippy / test<br/>Vitest, tsc, build, browser smoke]
  VERIFY --> DEV
  DEV --> REL[Developer review and approval<br/>per-phase briefs, release sign-off]
```

i.e.: **Developer → AI-assisted planning → model/provider routing →
agent execution → automated verification (cargo fmt/clippy/test,
Vitest, tsc, production build, browser smoke tests) → developer review
and approval**, with the developer issuing per-phase briefs and explicit
stop conditions and approving every phase before the next began.

### 8.2 Human decision-maker responsibilities (implemented fact)

The human owner retained, and exercised: requirements and the frozen
documentation baseline; architecture decisions and all deviation
registrations (D-01…D-19); prompt/brief authoring and review of AI
output; code review; test verification (all gates in Chapter 10 were
executed and inspected, not assumed); and release authorization (public
release and changelog decisions). AI output was never accepted without a
gate passing and human sign-off.

### 8.3 Boundaries of the claims (methodology concept, stated limits)

- This section **describes the actual process used** to develop this
  system; it is a process description, **not** a claim of verified
  direct system-to-system integration between OpenAI, OmniRoute, Agnes
  AI, and Hermes beyond the usage described above.
- **The codebase was not written by AI end-to-end.** The process was
  *developer-authored briefs + agent implementation + developer review*:
  requirements, architecture, deviation decisions, and all approvals
  were authored by the developer; agents executed bounded, verified
  work items.
- Automated verification (Chapter 10) is evidence that the *result* was
  correct; it is not evidence of how each line was produced, and no
  claim of that kind is made here.
- The general claims of this section (human oversight + automated
  verification is the appropriate mode for AI-assisted work on real
  codebases) align with the literature reviewed in §4.4 [7][8][9] —
  which is a *methodology concept* separate from the *implemented fact*
  of what this project did.

---

## Chapter 09 — System Implementation

*(DSRM activity 3 — design & development; iterative phases.)*

### 9.1 Phases (as recorded)

Per the roadmap in [`docs/ROADMAP.md`](../ROADMAP.md) and the deviation
register in the root [`README.md`](../../README.md), the delivered system
completes Phases 1–4 (the roadmap's "Reporting" content shipped in Phase
4 alongside the Git-reference fields, per D-15…D-19; see 9.4):

| Phase | Delivered content |
|---|---|
| 1 | Project foundation: Cargo backend (config, tracing, SQLite open + pragmas + migrator, `AppError` + error envelope, `GET /api/config` + `GET /api/health`, graceful shutdown); Vite/React/TS/Tailwind/shadcn frontend shell (AppShell, routing, typed API client, theme tokens); gates: clippy/fmt + tsc clean |
| 2 | Projects, tasks (lifecycle-validated quick actions, progress), dashboard (KPIs, charts, recent activity); canonical DB path (D-07), `chrono` (D-08), plain error enum (D-09), dark-token ordering fix (D-10) |
| 3 | Work logs; attachments (upload/download/delete, allow-list + UUID storage + orphan quarantine, D-13/D-14); catch-all route (D-12); Vitest + RTL test foundation (26 tests) |
| 4 | Git reference fields (FR-008; D-18 partial-PUT merge); reporting: Markdown/XLSX/PDF generation + preview endpoint (D-15…D-17, D-19); 13 report tests |
| Post-gate | Dashboard UI refinement (layout, badges, KPI grid, empty states) verified at 1440/768/390 viewports in both themes |

### 9.2 Key backend modules (Rust, Axum + SQLx)

Flat, beginner-oriented layout (deviation D-04, deliberate — extended,
never refactored): `main.rs` (boot, data dir, graceful shutdown),
`db.rs` (pool options: `create_if_missing`, WAL, busy timeout; migrator;
orphan reconciliation), `models.rs` (Serde types), `routes.rs` (Axum
router + tower-http CORS/trace layers), `handlers.rs` (all request
handlers), `validate.rs` (all field validation + the 13-extension
allow-list + MIME derivation), `errors.rs` (single `AppError` enum →
stable JSON envelope), `reports.rs` (Markdown via stdlib string
assembly only; XLSX via `rust_xlsxwriter` with three named sheets and
native date serials; PDF via `printpdf` with Helvetica base-14 fonts,
pagination and repeating table headers), `config.rs`. Code style: small
functions, explicit `?` propagation, no repository/DI layers; every new
concept is explained in the section-by-section
[`docs/RUST_BEGINNER_GUIDE.md`](../RUST_BEGINNER_GUIDE.md) (Indonesian).

### 9.3 Key frontend modules (React + TypeScript + Vite)

`pages/` (Dashboard, Projects, Tasks, TaskDetail, WorkLog, Attachments,
Reports, Settings), `components/` (`ui` — shadcn/ui primitives, `layout`,
`shared`), `services/api.ts` (typed fetch client + `ApiError`),
`lib/` (TanStack Query client, utils), `types/` (Zod mirrors of backend
rules), `test/` (Vitest + RTL: 4 spec files, 26 tests, with
`afterEach(cleanup)` and `importOriginal`-spreading mocks). Charts use
Recharts with animations disabled for deterministic verification; theme
tokens are HSL CSS variables with `hsl(var(--token))` usage.

### 9.4 Deviation summary (D-01…D-19)

All 19 deviations are registered with reason + impact in the root
[`README.md`](../../README.md) (full summary in Chapter 07). The register
is the project's deviation-control mechanism: the frozen baseline was
never edited; every implementation-level choice (port, filenames,
layouts, dependencies, sheet layout, endpoint additions, PUT merge
semantics) is traceable to a D-row.

---

## Chapter 10 — Testing and Evaluation

*(DSRM activities 4 & 5 — demonstration and evaluation.
Everything below was actually executed; the "not performed" list is
equally part of the evaluation record.)*

### 10.1 Demonstration (activity 4)

- Running system verified on loopback: backend `http://127.0.0.1:3000`
  (`GET /api/health` liveness), frontend dev server on port 5173;
  dashboard shows a Connected/Disconnected badge against backend
  reachability.
- Browser-driven verification of each feature area with seed data
  (projects → tasks → lifecycle transitions → work logs → attachments →
  reports → theme persistence across refresh and backend restart).
- Screenshot evidence: `docs/screenshots/` —
  `dashboard-refined-light.png`, `dashboard-light.png`,
  `phase2/tasks-light.png`, `phase2/dashboard-dark.png`,
  `phase2/dashboard-light.png`, `phase2/task-detail-light.png`,
  `phase2/projects-light.png`, `phase2/settings-light.png`,
  `phase3/dashboard-worklog-summary.png`,
  `phase3/task-detail-worklog-attachments.png`,
  `phase4/reports-page.png`.
- Responsive verification of the dashboard at 1440/768/390 px, in both
  themes, with overflow checks and a long-title truncation probe
  (no horizontal scroll; row layout held).

### 10.2 Executed gates (activity 5)

Categorized evidence (counts verified against the shipped code):

| Category | Gate | Result |
|---|---|---|
| Backend functional + validation + attachment-security + SQLite-init + fresh-install + dashboard/reporting | `cargo test` — **45 tests**: 38 integration tests across `backend/tests/` (`api`, `projects`, `tasks`, `work_logs`, `attachments`, `dashboard_settings`, `database`) + 7 in-module unit tests (`validate`, `handlers`), **including the 13 report tests** in `backend/tests/reports.rs` (content order, inclusion rule, empty period, XLSX sheet names/native dates, PDF page + header extraction, 370-day span rejection) | All passed |
| Frontend | **26 Vitest + React Testing Library tests** in `frontend/src/test/` (attachments 4, pages 10, reports 9, work-log 3) with mocked API service and `afterEach(cleanup)` | All passed |
| Static quality | `cargo fmt --check` clean; `cargo clippy --all-targets` — **zero warnings in project code** | Passed |
| Type + build | `tsc --noEmit` clean; production build (`tsc && vite build`) clean | Passed |
| Exported-file verification | Generated reports opened and **verified by content extraction**: Markdown by text inspection; XLSX by zip/`xl/workbook.xml` sheet-name inspection (Summary/Tasks/Work Logs); PDF by page-count + per-page text extraction (content present, headers repeated across pages) | Verified |
| Browser smoke | Dashboard at 1440/768/390 × dark/light, overflow + truncation probes (§10.1) | Passed |

These gates correspond, in test-strategy vocabulary [10][11], to dynamic
unit/integration/functional testing, static analysis as a quality gate,
and artifact-level content verification of exports.

### 10.3 Explicitly NOT performed

The following evaluations are *not* claimed anywhere in this document,
consistent with the frozen test strategy's planned-but-not-executed
items:

- **No usability study or user survey** (single-user artifact; the
  "user" is the developer-owner who directed and accepted each phase).
- **No performance benchmark** — NFR-001's targets (e.g. p95 list
  latency at 10k tasks, 30-day report timings) and the TC-31 load
  dataset were planned but not measured.
- **No Playwright end-to-end regression suite** (TC-32 offline job and
  E2E workflows remain planned, not executed).
- **No third-party review or independent code audit.**

Consequently, Chapter 12's claims rest on the executed gates above and
on documented design properties — not on user studies or benchmarks.

---

## Chapter 11 — Limitations and Future Work

### 11.1 Limitations by design (not defects)

Recorded in [`docs/ROADMAP.md`](../ROADMAP.md),
[`docs/SRS.md`](../SRS.md) §4 and the root [`README.md`](../../README.md):

- **Local-first, single-user:** one operator on one machine; no
  authentication, no multi-tenancy, no team features.
- **No cloud sync, no hosted deployment:** the loopback-only bind is
  intentional (NFR-002/004); backup/restore is a documented manual
  procedure (FR-013), not automated scheduling.
- **No Git execution:** branch/commit fields are inert validated
  reference data; no repository access of any kind (ADR-013/014,
  NFR-013) — reports reflect what the user recorded.
- **Report filters limited to the date range** (project/status filters
  deferred by D-15 to avoid changing the frozen API).
- **Reports cover work-log time and task state only** — no calendar
  integration, no automatic time capture.
- **Single-writer SQLite** — concurrent external writes to the DB file
  are not supported by design (WAL + busy timeout mitigate the supported
  single-app pattern).

### 11.2 Future work (planned, per the roadmap — not released)

From [`docs/ROADMAP.md`](../ROADMAP.md):

- **Roadmap Phase 6 — Quality & release:** complete the TC registry
  (incl. Playwright E2E for the defined workflows and the offline
  job), performance gate (NFR-001 measurements on a load dataset),
  Settings page completion, backup/restore procedure finalization,
  and release packaging (open question OQ-015).
- **Deferred reporting refinements:** project/status filters for
  exports (D-15), additional report content beyond the frozen
  definition.
- **Test-coverage completion:** E2E regression (TC-32) and load
  dataset performance validation (TC-31/AC-024), which this document
  reports as planned rather than executed (§10.3).
- **Evolution options (longer horizon, out of scope for v1):** optional
  multi-device sync within local-first principles [4], native app
  packaging, and calendar integration — each a new baseline, each
  requiring its own deviation-controlled change.

### 11.3 Methodological limits

The evaluation evidence is a single case (one project, one operator);
DSR's communicable knowledge is the *design logic* (deviation control,
frozen-baseline + gate discipline, server-authoritative exports,
inert-reference data) more than any statistical generalization. The
AI-assisted process description (Chapter 08) is bounded by its stated
limits: no verified system-to-system integration claims, no
AI-authorship claim for the whole codebase.

---

## Chapter 12 — Conclusion

The Personal SDLC Tracker is a complete, verified, local-first
instantiation of the problem it was built to solve: a single developer
tracking their own SDLC — tasks, effort, evidence, and manager-facing
reports — on their own machine, with no accounts, no cloud, and no
executed external processes.

Measured against the six DSRM activities [1][2], the record stands as:
a clearly identified and motivated problem (Ch. 02); objectives fixed to
a frozen, traceable requirements baseline (Ch. 03); a design-and-build
record with 19 registered deviations instead of silent drift (Chs. 06–07,
09); demonstration through a running loopback system with
screenshot evidence (Ch. 10.1); evaluation through the gates actually
executed — 45 backend tests, 26 frontend tests, zero clippy warnings,
clean type-check and production build, and content-verified
Markdown/XLSX/PDF exports — with the *not*-performed items stated
explicitly (Ch. 10); and communication through this package, the public
release artifacts, and the changelog (Ch. 12 of the DSRM process,
activity 6).

The human-in-the-loop AI-assisted process described in Chapter 08 is
offered as a bounded, honest account: developer briefs and approvals,
agent execution, and hard automated gates — the same oversight pattern
the reviewed literature supports [7]–[9].

Reproducible design knowledge for similar efforts: (i) freeze the
baseline and register every deviation; (ii) keep the backend
authoritative and the exports server-rendered; (iii) make the local
security properties structural (allow-lists, UUID storage keys,
loopback bind, no-process invariant); (iv) write the code to be read —
a flat, beginner-oriented Rust codebase doubles as its own teaching
material; and (v) report negative evidence (what was not tested) with
the same care as positive evidence.

---

## References

Academic literature (numbered; cited as [n]). Every item below was
verified as an existing publication by search (author + title + venue/
year) before inclusion; verification notes follow the list.

1. Hevner, A. R., March, S. T., Park, J., & Ram, S. (2004). Design
   Science in Information Systems Research. *MIS Quarterly, 28*(1),
   75–105. — *verified-by-search* (ACM Digital Library listing).
2. Peffers, K., Tuunanen, T., Rothenberger, M. A., & Chatterjee, S.
   (2007). A Design Science Research Methodology for Information Systems
   Research. *Journal of Management Information Systems, 24*(3), 45–77.
   — *verified-by-search* (publisher/DOI listings; the DSRM six-activity
   process).
3. van Aken, J. E. (2004). Management Research Based on the Paradigm of
   the Design Sciences: The Quest for Field-Tested and Grounded
   Technological Rules. *Journal of Management Studies, 41*(6),
   949–981. — *verified-by-search* (cited in verified design-science
   review literature, DOI 10.1111/j.1467-6486.2004.00430.x).
4. Kleppmann, M., Wiggins, A., van Hardenberg, P., & McGranaghan, M. F.
   (2019). Local-First Software: You Own Your Data, in spite of the
   Cloud. In *Proceedings of the 2019 ACM SIGPLAN International
   Symposium on New Ideas, New Paradigms, and Reflections on
   Programming and Software (Onward! '19)*, 154–178. —
   *verified-by-search* (ACM listing; a revised 2022 edition of the same
   article is hosted on the author's site).
5. Kleppmann, M. (2017). *Designing Data-Intensive Applications: The
   Big Ideas Behind Reliable, Scalable, and Maintainable Systems*.
   O'Reilly Media. — *verified-by-search* (O'Reilly catalog entry).
6. Pressman, R. S., & Maxim, B. R. *Software Engineering: A
   Practitioner's Approach*, 9th ed. McGraw-Hill Education. —
   *verified-by-search* (publisher product listing, edition + ISBN
   confirmed; publication year not asserted here).
7. Chen, M., Tworek, J., Jun, H., et al. (2021). Evaluating Large
   Language Models Trained on Code. *arXiv:2107.03374* (published at
   ICLR 2023). — *verified-by-search* (arXiv listing).
8. Jimenez, C. E., Yang, J., Wettig, A., Yao, S., Pei, K., Press, O.,
   & Narasimhan, K. (2023). SWE-bench: Can Language Models Resolve
   Real-World GitHub Issues? *arXiv:2310.06770* (published at ICLR
   2024). — *verified-by-search* (arXiv listing).
9. Peng, S., Kalliamvakou, E., Cihon, P., & Demirer, M. (2023). The
   Impact of AI on Developer Productivity: Evidence from GitHub
   Copilot. *arXiv:2302.06590*. — *verified-by-search* (arXiv listing).
10. Myers, G. J., Badgett, T., & Sandler, C. (2011). *The Art of
    Software Testing*, 3rd ed. Wiley. ISBN 978-1-118-03196-4. —
    *verified-by-search* (Wiley/ACM listing).
11. ISTQB (2023). *Standard Glossary of Terms Used in Software
    Testing* (Foundation Level, Version 4.1, 2023). —
    *verified-by-search* (official ISTQB glossary publication).

**Excluded as unverified (per the no-fabricated-citations rule):**

- Voss, C., Hess, T., & Voss, C. (2008), "Managing the Process of
  Designing Information Systems: The DSRM Approach" (*Journal of
  Decision Systems*), was proposed for inclusion but could not be
  confirmed by search (author + title + venue); it is therefore excluded
  and *excluded-unverified*. The DSRM process model is instead cited to
  its verified source [2].
- A specific 2021 "5th edition" citation of *The Art of Software Testing*
  (with a second co-author's name) could not be confirmed by search; the
  verified 3rd edition is cited instead [10] and *excluded-unverified*.

## Technology Documentation (official sources)

Official project documentation, kept separate from the academic
reference list (used for implementation details, not as literature):

- Rust language — <https://www.rust-lang.org/>
- Axum web framework guide — <https://axum.guide/>
- SQLx (including SQLite driver and migration runner) — <https://docs.rs/sqlx>
- SQLite (WAL documentation, `VACUUM INTO`) — <https://www.sqlite.org/>
- React — <https://react.dev/>
- Vite — <https://vite.dev/>
- TypeScript — <https://www.typescriptlang.org/>
- TanStack Query — <https://tanstack.com/query>
- Recharts — <https://recharts.org/>
- Tailwind CSS — <https://www.tailwindcss.com/>
- shadcn/ui — <https://ui.shadcn.com/>
- Tokio — <https://tokio.rs/>
- Serde — <https://serde.rs/>
- tower / tower-http — <https://docs.rs/tower>
- `rust_xlsxwriter` — <https://docs.rs/rust_xlsxwriter>
- `printpdf` — <https://docs.rs/printpdf>
- `chrono` — <https://docs.rs/chrono>
- Vitest / React Testing Library — <https://vitest.dev/>, <https://testing-library.com/>

---

*End of research documentation. Deviation register: root
[README.md](../../README.md). Frozen baseline: [docs/](../).*
