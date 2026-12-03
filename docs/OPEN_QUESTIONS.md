# Open Questions — Personal SDLC Tracker

**Purpose:** Decisions that need explicit approval before Phase 1. Each lists the recorded assumption so development can proceed on defaults if left unanswered.
**Related:** `PRD.md` §6 (assumptions A-01…A-09), `SRS.md`, `ROADMAP.md` gate rule.

| ID | Question | Recorded assumption (proceed-with) | Blocks |
|---|---|---|---|
| OQ-001 | Confirm attachment limits: 25 MB max file, 20 per task, 13-extension allow-list (A-07) | Proceed with these values | Phase 3 (upload module) |
| OQ-002 | Are same-day/overlapping work logs allowed by design (A-02), or should the UI warn when a day already has logs? | Allowed, no prohibition; simple sums | Phase 3 (totals semantics) |
| OQ-003 | Project deletion with tasks: keep 409 block, or offer "delete project and its tasks (cascade)"? | Blocked (A-03); cascade not shipped in v1.1 | Phase 2 |
| OQ-004 | Overdue definition: `target_end_date < today` (host local date, A-09) and status not COMPLETED/CANCELLED — correct? | Assumption as written | Phase 2 (dashboard) |
| OQ-005 | COMPLETED auto-rules: force progress=100 and fill `actual_end_date`=today when null (A-05) — acceptable? | Assumption as written | Phase 2 |
| OQ-006 | Report inclusion rule A-06 (logs in period OR open task touched in period) — confirm the "touched" branch (created/updated) | Assumption as written | Phase 5 |
| OQ-007 | PDF crate: approve `printpdf` as first choice with Markdown+XLSX-only fallback? | Recommended (ADR-006) | Phase 5 |
| OQ-008 | Task numbering: global `T-NNNN` sequence, auto-fill when blank (A-04)? Per-project sequences? | Global sequence | Phase 2 |
| OQ-009 | Backup: in-app "Create backup" trigger (VACUUM INTO + attachments copy) or documentation-only procedure in v1.1? | Documented procedure; in-app trigger is a nice-to-have | Phase 6 |
| OQ-010 | Default bind/port: `127.0.0.1:8080` (A-08)? Any reason to prefer another port (e.g., 3000/8888)? | 8080 | Phase 1 |
| OQ-011 | "Today" for overdue/weekly windows: host local time zone (A-09), or a settings-stored timezone? | Host local tz | Phase 2 |
| OQ-012 | _DELETED (v1.2)_ — was: Git commit list limit (no Git execution anymore; ADR-013) | — | — |
| OQ-013 | Cross-field task date validation: no enforcement at save time (only format checks) — acceptable, or should `actual_end_date ≥ start_date` be enforced? | No cross-field enforcement | Phase 2 |
| OQ-014 | Attachment type checking: extension + declared content-type only (current design), or add magic-byte sniffing? | Extension-based; sniffing optional hardening | Phase 3 |
| OQ-015 | Release packaging for Phase 6: plain `cargo build` + launcher script, `.dmg`, `.deb`, or none? | Launcher script for v1.1 | Phase 6 |
| OQ-016 | Default port conflicts: is anything already bound on 8080 on the target machines? | Assume free | Phase 1 |
| OQ-017 | _RESOLVED (v1.1 baseline freeze)_ — Commit hash validation: **strict hexadecimal** — 1–64 chars of `[0-9a-fA-F]` after trimming whitespace; short/uppercase allowed; non-hex or >64 chars → 422; blank = NULL. No existence check, no repository access, no Git execution. Decision recorded in `TECHNICAL_DECISIONS.md` ADR-014. | Strict hex (per approved decision) | Closed |

**Approval format:** "approve OQ-xxx as assumed" or "OQ-xxx: <decision>". Questions without answers at Phase-1 gate use the recorded assumption and are flagged in the Phase-1 kickoff log.
