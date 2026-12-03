# Test Strategy — Personal SDLC Tracker

**Purpose:** Planned test layers, tooling, and a TC-xxx registry mapped to acceptance criteria. **No tests have been executed — documentation phase only.**
**Related:** `ACCEPTANCE_CRITERIA.md` (matrix), `BACKEND_ARCHITECTURE.md` §5 (seams).

## 1. Layers and tooling

| Layer | Tools | Scope |
|---|---|---|
| Frontend component | Vitest + React Testing Library | badge/status components, empty/error states, form field behavior |
| Frontend integration | Vitest + TanStack Query `QueryClient` (test instance) + MSW (mock API) | invalidation after mutations, filter URL sync, report-page flow |
| Backend unit | `cargo test` (std `#[cfg(test)]`) | service rules: lifecycle transitions, auto-numbering, COMPLETED auto-rules, period math, Git-reference field validation |
| Backend API | `tower::TestClient` + Axum app factory + temp-file SQLite | every endpoint: status codes, envelopes, pagination, 4xx paths |
| Database | SQLx queries against temp DB files | migrations forward-apply, indexes exist, FK cascades, `VACUUM INTO` |
| File upload | API tests with real multipart bodies | 201/413/415/404/500 matrix; on-disk UUID keys; orphan reconciliation |
| No-process audit | CI static gate: no `std::process`/`tokio::process`/shell invocation in the backend crate (v1.2) | AC-023 (NFR-013) |
| Export | API tests asserting content-type, filename, non-empty body; snapshot-parse XLSX (open with reader lib) and PDF header/metadata; Markdown content assertions | AC-017…AC-019 |
| E2E | Playwright (planned; headless against built frontend + dev backend) | workflows 2, 3, 5, 6, 7 end-to-end, dark theme default |
| Performance | Rust criterion benchmark + load script generating 10k/50k dataset | AC-024 |
| Offline | CI job with network disabled for app run | AC-025 |

## 2. Test case registry (TC-xxx)

_Registry updated for the v1.2 requirement change (Git integration removed): TC-18…TC-22 and TC-30 redefined; Git fixture suites removed._

| TC | Ac | Case | Type |
|---|---|---|---|
| TC-01 | AC-001 | Dashboard counts/overdue/weekly/total with a fixture dataset of known values | API |
| TC-02 | AC-002 | Empty dashboard (fresh DB) returns zeroed KPIs + empty series | API |
| TC-03 | AC-003 | Project create/get/update/delete happy path + 409 name conflict (case-insensitive) | API |
| TC-04 | AC-004 | Project delete blocked while tasks exist; succeeds after task removal | API |
| TC-05 | AC-005 | Auto task_number sequence; explicit number; 409 duplicate | API+unit |
| TC-06 | AC-006 | Full lifecycle transition table (legal + illegal, all 6 statuses) | unit |
| TC-07 | AC-006/007 | COMPLETED auto rules; task delete cascades rows + files | API+unit |
| TC-08 | AC-009 | Every FR-003 validation rule (URL schemes, progress bounds, commit hash strict hex + length, length caps) | API |
| TC-09 | AC-008 | Filter/sort/pagination matrix incl. `search` + `target_from/to` | API |
| TC-10 | — | Project validation edge cases (name 120/121 chars, URL forms incl. `git@`) | API |
| TC-11 | AC-009 | 422 `details[]` lists all violated fields in one response (no fail-fast) | API |
| TC-12 | AC-010 | Same-day duplicate logs allowed; per-task and per-period sums exact | API |
| TC-13 | AC-011 | Duration 0/1/1440/1441 boundary; `task_id` immutable on PUT | API |
| TC-14 | AC-012 | Upload matrix: ok type, 413 boundary (25 MB), 415 type, 404 task, duplicate original names | API |
| TC-15 | AC-013 | Download headers (content-type, sanitized disposition); missing-file 404 `STORAGE_ERROR` | API |
| TC-16 | AC-013/020 | Orphan reconciliation: delete file externally → startup quarantines it; counts in storage-info | API+unit |
| TC-17 | — | Per-task attachment cap (20) → 409 `CONFLICT` | API |
| TC-18 | AC-014 | Git reference fields: valid `git_branch`/`commit_hash` stored on task and returned in API-008/010 | API+unit |
| TC-19 | AC-015 | Git reference validation matrix: (1) valid short hex `a1b2c3d`; (2) valid 40-char SHA-1; (3) valid 64-char SHA-256; (4) valid uppercase hex; (5) empty/blank = NULL accepted; (6) non-hex `xyz123`/`abc-123`/`commit123` → 422; (7) 65-char → 422; (8) whitespace-padded `  9f2c1ab  ` trimmed → accepted; (9) 422 response uses the standard error envelope naming `commit_hash`; branch rules unchanged | API+unit |
| TC-20 | AC-016 | Report dataset carries branch/commit values into MD/XLSX/PDF task rows | API |
| TC-21 | AC-023 | No-process audit gate: no `std::process`/`tokio::process` usage in backend crate (hard CI gate) | unit |
| TC-22 | AC-014/016 | Task detail displays branch/commit; copy affordance; values flow into report preview (frontend) | FE-integration |
| TC-23 | AC-017 | Markdown report content order, inclusion rule A-06, empty-period section | API |
| TC-24 | AC-018 | XLSX opens + sheet content; PDF header/parse + page count sanity | API |
| TC-25 | AC-019 | `from>to`, malformed, >370-day span → 400 | API |
| TC-26 | AC-020 | Settings upsert semantics, unknown-key 422, persistence across restart | API |
| TC-27 | AC-021 | Restart persistence: seed data → stop/start → full equality | API |
| TC-28 | AC-021 | SIGTERM mid-write leaves clean DB (integrity_check passes) | API |
| TC-29 | AC-022 | Backup (VACUUM INTO + copy) → wipe → restore → data identical | API |
| TC-30 | AC-023 | No-process re-audit (regression gate, NFR-013) — no external command execution of any kind | unit |
| TC-31 | AC-024 | Load dataset: list p95/dashboard/30-day report timings | perf |
| TC-32 | AC-025 | Offline CI run: all workflows pass with egress blocked | e2e |
| TC-33 | UI-010 | Task filters sync to URL; reload restores filtered view | FE-integration |
| TC-34 | UI-012…014 | Skeleton/empty/error state rendering per view | FE-component |
| TC-35 | — | Multipart upload of filename with `../`/control chars → stored UUID key, sanitized download name | API |

## 3. Quality gates (planned)

- `cargo clippy -D warnings`, `cargo fmt --check`, `tsc --noEmit`, `eslint` green on merge.
- TC-21/TC-30 (no-process audit: the crate must never gain external command execution) run in every CI pipeline — hard gate, mirrors NFR-013.
- Export tests never assert visual layout beyond content + openability; PDF visual regression is out of scope for v1.1.
