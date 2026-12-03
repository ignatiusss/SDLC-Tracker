# Backend Architecture — Personal SDLC Tracker

**Purpose:** Define the Rust/Axum module structure, layer responsibilities, and error model.
**Related:** `SYSTEM_ARCHITECTURE.md`, `DATABASE_DESIGN.md`, `API_SPECIFICATION.md`, `TECHNICAL_DECISIONS.md`.

## 1. Crate layout

Single binary crate `sdlc-tracker` (no workspace in v1.1 — fewer moving parts; split later if integration tests demand it).

```
backend/
  Cargo.toml
  migrations/            # 0001_init.sql, 0002_… (SQLx migration files)
  src/
    main.rs              # config load, tracing init, DB open + pragmas + migrations,
                         # orphan reconciliation, server build, graceful shutdown
    config/              # Config struct (bind addr, data dir, limits, log level),
                         # config.toml loading with defaults
    database/            # SqlitePool init, pragma application, migration runner,
                         # backup (VACUUM INTO) helper
    models/              # DB rows (sqlx-derive) + domain structs + serde DTOs
    routes/              # Axum Router assembly, path/query param extraction
    handlers/            # thin: decode DTO → call service → map AppError → JSON/bytes
    services/            # business logic: TaskService, ProjectService, WorkLogService,
                         # AttachmentService, ReportService, DashboardService,
                         # SettingsService
    repositories/        # SQLx query sets: projects.rs, tasks.rs, work_logs.rs,
                         # attachments.rs, settings.rs
    integrations/
      storage.rs         # attachment filesystem operations, orphan reconciliation
      export/            # markdown.rs, excel.rs, pdf.rs (behind one ReportRenderer trait)
    middleware/          # tracing request logs, panic→500 catch, static-file serving
    errors/              # AppError enum (thiserror) + IntoResponse mapping
```

**Export layout (normative):** XLSX = 3 sheets exactly as API-023. PDF = A4 portrait, 10 pt, title block (period + generated-at), summary table, per-project task tables with repeating header row and no row split across pages; Markdown = section-per-project with the same content order. All three render one shared in-memory report dataset, so content parity is structural (FR-010, AC-018).

## 2. Layer responsibilities and dependency rules

| Layer | Owns | Must not |
|---|---|---|
| routes | HTTP shape (paths, methods, query params), request/response types | logic |
| handlers | DTO (de)serialization, calling one service method, mapping `AppError` to responses | direct SQL, direct fs |
| services | validation, lifecycle rules, transactions, orchestration of integrations | HTTP types beyond DTOs |
| repositories | all SQL (typed SQLx queries), pagination math | business rules |
| models | entities, enums, DTOs | logic |
| integrations | filesystem, export rendering (no external processes — NFR-013) | DB access |
| errors | one `AppError` enum, single `IntoResponse` impl | — |

Dependency direction: `routes → handlers → services → {repositories, integrations} → database`. Nothing in `integrations` imports `services`. Export code compiles behind one `ReportRenderer` trait so a different PDF/XLSX library is a service-level swap, not a rewrite (ADR-006).

## 3. Error model

```rust
pub enum AppError {
    Validation(Vec<FieldError>),      // 422
    NotFound(&'static str),           // 404
    Conflict(ConflictKind),           // 409: DuplicateTaskNumber, IllegalTransition, ProjectHasTasks
    PayloadTooLarge,                  // 413
    UnsupportedMediaType,             // 415
    Storage(String), ExportFailed(String), Database(String), Internal(anyhow::Error),
}
```

- Every variant has `code`, stable human-readable `message`, optional `details` — serialized to the envelope from `SYSTEM_ARCHITECTURE.md` §4.
- `handler_boundary` middleware converts panics into `500 INTERNAL` with a logged error id; no panic ever returns a stack trace to the client.
- No Git endpoints remain after the v1.2 requirement change; the application spawns no external processes (NFR-013), so there are no subprocess-derived error variants.
- Git reference validation (SRS FR-008, OQ-017/ADR-014) lives in `TaskService`: `commit_hash` trimmed then matched against strict hex `[0-9a-fA-F]{1,64}`; `git_branch` trimmed, 1–100 chars, pattern-checked. Violations surface as `Validation` → 422 envelope (NFR-005: backend authoritative over the frontend's identical Zod rules).

## 4. Concurrency and durability

- One `SqlitePool` (single connection; SQLite is single-writer — pool size 1, NFR-003).
- WAL + `busy_timeout=5000` + `foreign_keys=ON` applied on open (FR-012/NFR-014).
- Multi-statement operations (task delete cascade + file cleanup) wrap DB statements in one transaction; file operations are best-effort with reconciliation (FR-007).
- `main.rs` handles `SIGTERM/SIGINT`: stop accepting → drain (≤5 s) → WAL checkpoint → exit.

## 5. Testing seams (planned, per `TEST_STRATEGY.md`)

Services take `&dyn TaskRepository`-style traits (one impl, `Rc<Sqlite>` in tests) so unit tests run against in-memory SQLite without HTTP. `tower::TestClient` covers API tests. A CI audit gate verifies the crate contains no process-spawning API (no `std::process`/`tokio::process` usage anywhere) — NFR-013/TC-30.

## 6. Dependency notes

Proposed (not yet installed/evaluated — see `TECHNICAL_DECISIONS.md`): `axum 0.8`, `tokio (rt-multi-thread, signal)`, `sqlx (sqlite, runtime-tokio)`, `serde`/`serde_json`, `tower` + `tower-http (cors, trace, fs)`, `tracing`/`tracing-subscriber (json)`, `thiserror`, `anyhow`, `uuid (v4)`, `chrono`/`time`, `multer` (multipart, if Axum's built-in is insufficient), `rust_xlsxwriter`, one of `genpdf`/`printpdf`, `toml` (config). No Git library (CLI or libgit2) — v1.2 removed Git integration (ADR-013). Compatibility/maintenance status is recorded per ADR before implementation begins; nothing is claimed tested.
