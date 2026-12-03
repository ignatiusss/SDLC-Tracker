# Security Policy

## Scope

Personal SDLC Tracker (the application in SDLC Learning Lab) is a **local-first, single-user application**. By design it:

- Binds to loopback only (`127.0.0.1:3000`) and exposes no public service
- Has no authentication, accounts, or multi-tenancy (single human operator on one machine)
- Has no cloud infrastructure, no external data transmission, and no telemetry
- Stores everything locally: SQLite (`data/sdlc-tracker.sqlite`) and the local filesystem (`data/attachments/`)

Security is therefore about **local data integrity and input hygiene**, not network defense. Threat-model details: `docs/SECURITY_AND_RISK.md`.

## Reporting vulnerabilities

1. **Preferred:** use GitHub's **Private Vulnerability Reporting** for this repository if it is enabled (Security tab → "Report a vulnerability").
2. **Alternative:** open a GitHub **Security Advisory** (Security tab → "New security advisory") marked as un-disclosed, or a normal issue if you prefer public reporting.

Please do **not** open issues containing exploit code or real personal data, and do not attach your local database or attachment files to reports.

## Security practices implemented

Factual controls in the released code (see `backend/src/` for implementations and `docs/SECURITY_AND_RISK.md` for the full register):

- **Attachment extension allow-list** — uploads are restricted to 13 document/screenshot extensions (`backend/src/validate.rs`); the stored MIME type is derived from the validated extension, never from a client header
- **Size limit** — single file ≤ 25 MB (API-001)
- **Sanitized storage keys** — attachment files are stored as `<task_id>/<uuid>`, not with client-supplied filenames; the client filename is metadata only
- **Path traversal protection** — attachment download endpoints resolve the ID through the database (not through user input), so crafted paths cannot reach outside `data/attachments/`
- **Server-side validation** — all inputs are validated in `backend/src/validate.rs` (lengths, enums, strict-hex commit hashes, date rules); the frontend validates with mirrored Zod schemas but the backend is authoritative
- **No automatic Git execution** — `git_branch`/`commit_hash` are inert, validated text fields; the application never shells out (v1.2 decision, ADR-013/014)
- **Local storage only** — SQLite in WAL mode on the local filesystem; no network persistence, no secrets stored in the database
- **Environment handling** — configuration comes from `VITE_API_BASE` (loopback URL only; see `frontend/.env.example`); no credentials are read or stored by the application

## Out of scope

Authentication, authorization, network-level abuse, and cloud/transport security — the application has none of those surfaces. If you self-host or modify the app (e.g., expose it beyond loopback), you own the resulting security posture.
