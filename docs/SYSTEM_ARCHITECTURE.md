# System Architecture — Personal SDLC Tracker

**Purpose:** Overall runtime view, component boundaries, frontend–backend integration contract, and key sequence flows.
**Related:** `FRONTEND_ARCHITECTURE.md`, `BACKEND_ARCHITECTURE.md`, `API_SPECIFICATION.md`.

## 1. Runtime topology

```mermaid
flowchart LR
  subgraph Browser
    FE[React SPA<br/>Vite dev :5173 / built static]
  end
  subgraph "Local machine"
    BE[Rust/Axum backend<br/>binds 127.0.0.1:8080]
    DB[(SQLite WAL<br/>data/sdlc.db)]
    FS[Attachments<br/>data/attachments/]
    LOG[Logs<br/>data/logs/]
  end
  FE -- "REST/JSON + multipart" --> BE
  BE --> DB
  BE --> FS
  BE --> LOG
```

- Single process: the backend also serves the built frontend static files in production (Tower static layer). In development, Vite dev server proxies/points to `:8080` via a base-URL setting.
- No external services. No cloud. (NFR-002.)
- No external process execution: the app never shells out — no Git CLI, no repository access, no subprocess of any kind (NFR-013, v1.2).
- Frontend **never** touches SQLite directly; every state change goes through the backend; Git branch/commit are inert task text fields (task rule §5, master brief).

## 2. Layer model (both stacks)

```mermaid
flowchart TB
  U[User] --> UI
  subgraph Frontend
    UI[React views (features/)] --> FAPI[services/ API client<br/>fetch + typed errors]
    UI --> Q[TanStack Query cache<br/>query keys + invalidation]
  end
  subgraph Backend
    FAPI --> RT[routes/]
    RT --> H[handlers/ : DTO decode, auth-less]
    H --> S[services/ : validation, business rules, transactions]
    S --> R[repositories/ : SQLx queries]
    S --> I[integrations/: storage.rs, export/]
    R --> D[(SQLite)]
    I --> D
    I --> FS[filesystem]
  end
```

Dependency direction is strictly downward: `routes → handlers → services → repositories → database`. `integrations/*` are called by services only. No layer calls "up". Errors flow up as typed `AppError` values and are converted to the JSON envelope once, at the handler boundary.

## 3. Frontend–backend integration contract

| Concern | Rule |
|---|---|
| Transport | HTTP/1.1 REST, JSON (`application/json`), multipart only for attachment upload, binary streams for downloads/reports |
| Base URL | `VITE_API_BASE` (default `http://127.0.0.1:8080`); dev server CORS: `localhost:5173`, `localhost:4173` only |
| Errors | One envelope for all errors (§4); client maps `code` → user-facing messages |
| Files | Upload via `FormData`; download/report via `fetch` → `Blob` → object URL (never direct navigation) |
| Git reference | Branch/commit are plain task text fields (API-009/011) shown in task detail and reports; `commit_hash` is strict hex `[0-9a-fA-F]{1,64}` after trimming (SRS FR-008, OQ-017 resolved/ADR-014). No Git API, no repository access, no execution (v1.2) |
| Loading/empty/error | Every data view has explicit states (see `UI_UX_SPECIFICATION.md` UI-012…UI-014) |

### 4. Error envelope (single source of truth)

```json
{ "error": { "code": "VALIDATION_ERROR", "message": "Field duration_minutes must be at least 1",
             "details": [ { "field": "duration_minutes", "reason": "out_of_range" } ] } }
```

Codes: `VALIDATION_ERROR` (422/400), `NOT_FOUND` (404), `CONFLICT` (409), `INVALID_TRANSITION` (409), `PAYLOAD_TOO_LARGE` (413), `UNSUPPORTED_MEDIA_TYPE` (415), `EXPORT_FAILED` / `STORAGE_ERROR` / `DATABASE_ERROR` / `INTERNAL` (500). (Git inspection codes `GIT_EXECUTABLE_MISSING`/`REPO_INVALID`/`EMPTY_REPO`/`GIT_OPERATION_FAILED` were removed in v1.2 with the Git module.) Full table in `API_SPECIFICATION.md` §3.

## 5. Key sequence diagrams

### 5.1 Create task

```mermaid
sequenceDiagram
  participant U as User
  participant FE as React form (RHF+Zod)
  participant Q as TanStack Query
  participant API as /api/tasks
  participant S as TaskService
  participant DB as SQLite
  U->>FE: fill form, submit
  FE->>FE: zod.safeParse (client gate)
  FE->>Q: useMutation createTask
  Q->>API: POST /api/tasks (JSON)
  API->>S: create(dto)
  S->>S: validate + lifecycle + auto task_number/COMPLETED rules
  S->>DB: INSERT (transaction)
  DB-->>S: row
  S-->>API: Task (201)
  API-->>Q: Task
  Q->>Q: invalidate ['tasks'], ['dashboard'], ['projects']
  Q-->>FE: success toast
```

### 5.2 Add work log

Same shape: form → `POST /api/tasks/:id/logs` → service validates parent existence (404) and duration range (422) → insert → invalidate `['logs', taskId]`, `['task', taskId]`, `['dashboard']`.

### 5.3 Upload attachment

```mermaid
sequenceDiagram
  participant FE
  participant API as /api/tasks/:id/attachments
  participant S as AttachmentService
  participant FS as data/attachments/
  FE->>API: multipart/form-data (file)
  API->>S: stream with 25MB cap
  S->>FS: write <task_id>/<uuid>.<ext>
  FS-->>S: ok
  S->>API: INSERT attachment row (same transaction as size check)
  API-->>FE: 201 Attachment
  Note over API,S: size breach → 413, file discarded; bad ext → 415, nothing written
```

### 5.4 Generate report

```mermaid
sequenceDiagram
  participant FE
  participant API as /api/reports/pdf
  participant S as ReportService
  participant X as export/pdf.rs
  participant DB
  FE->>API: GET ?from=..&to=.. (preset or custom)
  API->>S: generate(period)
  S->>DB: tasks + work_logs + projects (inclusion rule A-06)
  DB-->>S: report dataset
  S->>X: render(dataset) -> Vec<u8>
  X-->>S: document
  S-->>API: bytes + Content-Disposition
  API-->>FE: 200 application/pdf (client: Blob → download)
  Note over S,X: failure → 500 EXPORT_FAILED, no partial file returned
```

## 6. Configuration and data layout

```
<app-data-dir>/            # default: ./data or $SDLCT_DATA_DIR
  sdlc.db                  # SQLite (WAL: sdlc.db-wal, -shm)
  attachments/<task_id>/   # UUID-named files
  attachments/orphan-quarantine/
  logs/app-YYYY-MM-DD.jsonl
  config.toml              # bind address/port, data dir, limits overrides (optional)
```

Startup order: load config → open DB (pragmas) → run migrations → reconcile attachment orphans → register routes → serve.
