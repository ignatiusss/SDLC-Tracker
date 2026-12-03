# Security and Risk — Personal SDLC Tracker

**Purpose:** Security controls, edge-case handling strategies, and the risk register (severity + mitigation).
**Related:** `SRS.md` (NFR-004/005/012/013), `DATABASE_DESIGN.md`, `API_SPECIFICATION.md`.

## 1. Threat model (local single-user)

Trust boundary: **the browser is untrusted input; the local machine is the threat surface.** No authentication (out of scope), so the controls are: bind address, CORS allow-list, input validation, filesystem safety, and the hard no-external-process invariant (NFR-013, v1.2: no Git execution of any kind).

## 2. Security controls

| Control | Where | Covers |
|---|---|---|
| Bind `127.0.0.1` by default; config override is explicit (A-08) | `config/`, NFR-004 | No LAN exposure by default |
| CORS restricted to `localhost:5173`/`4173` (dev); same-origin in prod | middleware | Cross-origin requests from other local apps blocked |
| All endpoint inputs re-validated server-side (never trust forms) | services, NFR-005 | 422s with field details |
| URL fields: `http(s)://` (tasks doc_url), `http(s)://` or `git@` (repo URL); other schemes rejected | TaskService/ProjectService | `javascript:`/`file:` injection into stored links |
| Attachment storage: UUID storage keys, original name metadata-only, extension allow-list, 25 MB cap, stream-and-discard on breach | integrations/storage.rs, FR-007 | Path traversal, disk-filling, malware-ish upload persistence |
| Download disposition name re-sanitized (strip `/`, `\`, control chars) | storage.rs | Header injection |
| Git: no execution at all — branch/commit are inert task text fields; the backend crate has no process-spawning API (v1.2) | backend, NFR-013 | command injection / repository mutation / hang — eliminated by absence |
| No-process audit in CI: no `std::process`/`tokio::process`/shell in the crate (TC-21/TC-30, hard gate) | test infra | drift back to external command execution |
| SQLite: WAL + single writer + `busy_timeout` | database/ | Lock errors, torn writes |
| Graceful shutdown + WAL checkpoint | main.rs, NFR-014 | Data loss on Ctrl+C |
| Logging: structured, no file contents; error ids for 500s | middleware | Debuggability without leakage |
| No secrets, no auth tokens in settings | FR-011 key set | — |

## 3. Edge cases and handling strategies

| # | Case | Strategy |
|---|---|---|
| E-01 | _deleted (v1.2)_ — was: invalid/inaccessible Git repo path (no Git integration; ADR-013) | — |
| E-02 | _deleted (v1.2)_ — was: repository with no commits (unborn HEAD) | — |
| E-03 | _deleted (v1.2)_ — was: missing Git executable | — |
| E-04 | _deleted (v1.2)_ — was: deleted local repository | — |
| E-05 | Invalid documentation URLs | Rejected at write time (422); legacy/bad values only possible via DB tamper → UI renders link inertly (no fetch) |
| E-06 | Invalid date ranges (work log filters, report ranges) | 422/400 with message; `from > to` rejected; report span capped at 370 days |
| E-07 | Overlapping work logs | Allowed by design (A-02); totals are sums; UI shows per-day entries so overlap is visible |
| E-08 | Task deletion with existing logs | DB cascade (transactional); UI confirm dialog names the counts |
| E-09 | Task deletion with attachments | DB cascade + best-effort file deletion; failures counted as orphans in storage info |
| E-10 | Large file uploads | Streamed with cap; 413 before anything is persisted; no row on failure |
| E-11 | Unsupported attachment formats | 415; allow-list shown in the upload widget's helper text |
| E-12 | SQLite database locking | WAL + `busy_timeout=5000` + single-writer pool; a contended write surfaces as 500 `DATABASE_ERROR` (logged), never a hang |
| E-13 | Export failures | 500 `EXPORT_FAILED` only after full render to memory; no partial downloads; Markdown has zero external dependencies (lowest failure mode) |
| E-14 | Application restart and data persistence | FR-012/NFR-014: WAL replay on open, migrations forward-only, reconciliation pass |
| E-15 | Missing storage directory | Created on startup (with parent); creation failure → startup abort with clear log |
| E-16 | Corrupted database | `PRAGMA integrity_check` offered from Settings; supported recovery = restore from last backup (FR-013 procedure) |
| E-17 | Insufficient disk space | Uploads/reports surface 500 `STORAGE_ERROR` with message; storage-info shows free space; no silent truncation |
| E-18 | Orphan attachment files | Startup reconciliation moves to `orphan-quarantine/` (never deletes user content automatically); count visible in Settings |
| E-19 | _deleted (v1.2)_ — was: detached HEAD / unborn HEAD (no Git integration; ADR-013) | — |
| E-20 | Malformed Git reference values typed by the user | `commit_hash` is strict-hex validated at save time (OQ-017/ADR-014 — typos rejected with 422); `git_branch` remains free reference text, so branch typos are stored/displayed/reported as-is (no repository verification) |

## 4. Risk register

| ID | Risk | Severity | Likelihood | Mitigation / owner |
|---|---|---|---|---|
| R-01 | Data loss: attachment dir and DB diverge after crash | High | Low | Row-first writes, reconciliation, quarantine, documented backup (E-09/E-18); backup procedure on Settings |
| R-02 | Hostile text pasted into Git branch/commit fields (injection-style content) | Low | Med | values stored as inert TEXT, HTML-escaped in UI, never fetched/evaluated/shelled; no process execution anywhere (NFR-013, TC-21/TC-30) |
| R-03 | PDF export library unmaintained (genpdf/printpdf are low-activity crates) | Med | Med | Renderer trait isolates the choice (ADR-006); Markdown remains dependency-free fallback; evaluation milestone in Phase 5 |
| R-04 | Local browser exploit could hit the unauthenticated API | Med | Low | Loopback bind + CORS allow-list (NFR-004); documented residual risk, accepted in scope |
| R-05 | SQLite lock errors if a user opens the DB externally (e.g., in DBeaver) | Med | Med | WAL + busy timeout; documented "close other handles" guidance in Settings |
| R-06 | Unambiguous rule gaps (overdue, overlaps, deletion) delay dev | Low | High | Assumptions A-01…A-09 recorded; OQ list forces explicit approval before Phase 1 |
| R-07 | Report volume growth (large custom ranges) | Low | Low | 370-day cap; streaming render of sections; NFR-001 timing targets |
| R-08 | shadcn/ui version drift breaking Tailwind v4 tokens | Low | Med | Pin versions at Phase 1; theme tokens isolated in `styles/` (UI-020) |

## 5. Residual accepted risks

No auth (scope decision), browser-served local data (loopback only), no scheduled backups (documented manual procedure in v1.1), no integrity check of attachment file contents (type-by-extension only — content sniffing optional, see OQ-014), Git reference data reflects user entry only (commit hash is strict-hex validated, branch typos flow into reports; see E-20).
