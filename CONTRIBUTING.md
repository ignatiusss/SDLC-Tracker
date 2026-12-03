# Contributing to Personal SDLC Tracker

Personal SDLC Tracker is a local-first, single-user tool. Contributions should respect its design constraints: **no cloud, no authentication, no automatic Git execution, loopback-only**.

## Project overview

- `backend/` — Rust + Axum + SQLx + SQLite (REST API, migrations, report export)
- `frontend/` — React 18 + TypeScript + Vite (SPA)
- `docs/` — frozen documentation baseline (PRD/SRS/architecture/API/…) plus the Rust beginner guide and screenshots
- `data/` — local application data (gitignored; never commit it)

The frozen documentation baseline is described in `docs/` and the deviation record in `README.md` (D-01…D-19). When in doubt about intended behavior, the SRS + API specification win.

## Prerequisites

- Rust stable (Cargo)
- Node.js 18+ with npm
- macOS: Xcode Command Line Tools

## Running locally

```bash
# Backend (auto-creates the database and runs migrations)
cd backend
cargo run                    # http://127.0.0.1:3000

# Frontend (second terminal)
cd frontend
npm install
npm run dev                  # http://localhost:5173
```

## Tests

```bash
cd backend
cargo test                   # integration tests (temp databases; never touches data/)

cd frontend
npm test                     # Vitest + React Testing Library
npm run typecheck            # tsc --noEmit
npm run build                # production build
```

## Code conventions

**Rust (backend):**

- Beginner-readable style: small functions, one job per module, `Result`/`?` for error propagation; avoid generics/traits/abstractions unless genuinely needed
- All SQL lives in SQLx queries (no string-concatenated SQL outside the documented `WHERE 1=1` QueryBuilder pattern)
- No new error crates: use the existing `AppError` enum (`src/errors.rs`)
- `cargo fmt --check` must stay clean; `cargo clippy --all-targets` must be warning-free
- Do not add dependencies without recording the decision in `docs/TECHNICAL_DECISIONS.md` + `README.md` (stack table) and a deviation note if it touches the frozen contract

**TypeScript/React (frontend):**

- Components stay in `src/components/{ui,layout,shared}`; pages in `src/pages/`; server data only through TanStack Query + `src/services/api.ts`
- Keep TypeScript strict: no `any`, no new untyped props; preserve existing types in `src/types/api.ts`
- Use the existing Tailwind + shadcn/ui primitives; do not introduce a new UI library
- No new runtime dependencies unless they replace/extend an existing one and are listed here first

## Commit messages

Conventional, short, imperative:

- `feat:` — new user-facing capability
- `fix:` — behavior correction without API change
- `docs:` — documentation, README, screenshots
- `refactor:` — structure change with identical behavior
- `test:` — test additions/changes
- `chore:` — tooling, build, metadata

Examples: `feat: add report export presets`, `fix: clamp progress percent to 0–100 in dashboard`.

## Pull requests

1. One concern per PR; keep diffs small and reviewable
2. Include: what changed, why, which requirement/ID it implements (FR/API/AC when relevant)
3. All gates must pass: `cargo fmt --check && cargo clippy --all-targets && cargo test` (backend) and `npm test && npm run typecheck && npm run build` (frontend)
4. No changes to the frozen API contract without a deviation record (README D-table) first
5. Never commit `data/`, `*.env`, or any local runtime files

## Bug reports

Include: OS, Rust/Node versions, the failing step, and (for backend issues) `RUST_LOG=debug cargo run` output. Reproduction data should be minimal; never attach your real `data/sdlc-tracker.sqlite` or attachment files to a public issue — use fresh demo data.

## Feature requests

Open an issue describing the use case. Remember the design constraints: local-first, single-user, no cloud, no auth, no automatic Git execution. Ideas that require any of those need an explicit owner decision first.
