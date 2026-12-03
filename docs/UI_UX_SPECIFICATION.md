# UI/UX Specification — Personal SDLC Tracker

**Purpose:** Normative UI rules: layout, components, states, theming, responsiveness.
**Related:** `FRONTEND_ARCHITECTURE.md`, `USER_WORKFLOWS.md`, `SRS.md`.

## 1. Layout (UI-001…UI-006)

| ID | Rule |
|---|---|
| UI-001 | App shell: left sidebar (icon + label) with Dashboard, Projects, Tasks, Reports, Settings; compact topbar with app name, current page title, and a global "New task" shortcut button. |
| UI-002 | Sidebar collapses to icon rail at < 1024 px; labels restored on hover (tooltip). |
| UI-003 | Content area uses 12-column grid, 24 px gutters, 16 px base; page max-width 1440 px centered on very wide screens. |
| UI-004 | Tables: sticky header, row height compact (~44 px), sortable columns show arrow affordance, right-aligned numeric columns. |
| UI-005 | Modals for create/edit forms (dialog, centered, max-width 640 px; task form 720 px); destructive confirm dialogs always name the affected entity. |
| UI-006 | Breadcrumb / back affordance on detail pages (Task detail ← Tasks). |

```mermaid
flowchart LR
  S[Sidebar] --> D[/ / Dashboard]
  S --> P[/ /projects]
  S --> T[/ /tasks] --> TD[/ /tasks/:id]
  S --> R[/ /reports]
  S --> SET[/ /settings]
  TD -->|tabs| WL[Work Logs] & AT[Attachments] & OV[Overview]
```

## 2. Components (UI-007…UI-011)

| ID | Rule |
|---|---|
| UI-007 | **KPI card**: title, big number, delta/subline, optional icon; 2×4 grid on dashboard, wraps to 1–2 columns below 1024 px. |
| UI-008 | **Status badges**: TODO (muted), IN_PROGRESS (blue), IN_REVIEW (amber), BLOCKED (red), COMPLETED (green), CANCELLED (gray strikethrough). **Priority badges**: LOW (gray) → CRITICAL (red, filled). |
| UI-009 | **Progress indicator**: linear bar in tables (0–100% with label); ring in task detail header. |
| UI-010 | **Filter bar** (tasks/projects): search input (debounced 300 ms), status/priority/category/project select chips, date-range pair for target dates, clear-all. Filters sync to URL query params (shareable/reloadable views). |
| UI-011 | **Chart**: weekly activity = grouped bar (minutes) + line (log count), Recharts, fixed 280 px height, tooltip shows per-day breakdown; palette uses theme tokens. |

## 3. States (UI-012…UI-014)

| ID | Rule |
|---|---|
| UI-012 | **Loading**: skeletons matching final layout (KPI card blocks, table rows ×6, chart box) — no spinners around content. |
| UI-013 | **Empty**: one line of copy + one primary CTA per view ("No tasks yet — create your first task"). |
| UI-014 | **Error**: inline banner with `ApiError.message` + Retry (GETs); forms show field-level 422 details; 409 shows dedicated conflict copy (e.g., "This project still has N tasks — delete them first"). |

## 4. Forms (UI-015…UI-017)

| ID | Rule |
|---|---|
| UI-015 | React Hook Form + Zod; submit disabled while a mutation is in flight (button spinner); Enter submits. |
| UI-016 | Task form sections: Basics (number*, project*, title*), Classification (category, priority), Dates (assigned/start/target/actual), Links (doc URL, Git branch, commit hash — manual reference fields with helper text "entered manually — the app does not run Git"; commit hash field hint "hex characters (0-9, a-f), 1–64 after trimming — e.g. SHA-1 40 / SHA-256 64", live client-side validation of the strict hex rule with inline error on violation, OQ-017), Notes (description, result, blockers) — collapsible "Advanced" group for dates/links. |
| UI-017 | Quick actions on task rows: status dropdown (lifecycle-validated, disabled options show tooltip of legal targets), progress slider (0–100, snap 5%), edit, delete (confirm). |

## 5. Reports UI (UI-018…UI-019)

| ID | Rule |
|---|---|
| UI-018 | Presets as segmented control (Daily / Weekly / Monthly / Custom); custom reveals date pair; range validation message on violation; "Include open tasks touched in period" note (rule A-06). |
| UI-019 | Markdown: side-by-side preview + "Download .md"; PDF/XLSX: "Generate" triggers download (progress indicator, timeout at 30 s → error toast). Filename echoed from `Content-Disposition`. |

## 6. Theming (UI-020…UI-021)

| ID | Rule |
|---|---|
| UI-020 | Dark default (A-08 baseline), light optional via Settings → theme. Tokens = shadcn CSS variables (`--background`, `--card`, `--foreground`, `--muted`, `--primary`, `--destructive`, …) scoped per theme; components never use raw hex outside the token files. |
| UI-021 | Typography: Inter (or system-ui fallback) 13 px UI base, tabular-nums for metrics; 14 px in tables; page titles 16 px semibold. 4 px spacing scale. |

## 7. Settings page structure (UI-022)

Sections: Preferences (theme, default report format), Storage info (DB size, attachments usage, orphan/quarantine counts, data dir path, open-folder action), Backup & restore (procedure text, last-backup info, "Create backup" once OQ-009 resolves in-app). (The Git settings section — executable path, commit limit — was removed in v1.2 with the Git integration; ADR-013.)

## 8. Accessibility and density

- Keyboard-navigable tables (row focus + Enter opens detail); all inputs labeled; toasts are `role="status"`; contrast AA on both themes; focus rings visible.
- Density: compact default; no "comfortable" mode in v1.1 (out of scope).
