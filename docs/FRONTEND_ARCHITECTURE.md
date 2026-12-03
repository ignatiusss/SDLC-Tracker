# Frontend Architecture — Personal SDLC Tracker

**Purpose:** Define the React/TypeScript module structure, data flow, and UI strategy.
**Related:** `UI_UX_SPECIFICATION.md`, `SYSTEM_ARCHITECTURE.md`, `API_SPECIFICATION.md`.

## 1. Module structure

```
frontend/
  src/
    main.tsx                # entry: mount app, load theme, providers
    app/
      router/               # React Router v7 route table + layout routes
      providers/            # QueryClientProvider, Toaster, theme provider
    components/
      ui/                   # shadcn/ui primitives (button, table, dialog, …)
      layout/               # AppShell (sidebar + topbar), PageHeader, Breadcrumbs
      shared/               # StatusBadge, PriorityBadge, ProgressRing, EmptyState,
                            # ErrorState, PaginationControls, DateRangePicker
    features/
      dashboard/            # KPI cards, weekly-activity chart, recent-activity list
      projects/             # list, create/edit dialog, delete confirm
      tasks/                # list (filters/sort), create/edit form, detail page (tabs)
      work-logs/            # log form, history table, period totals
      attachments/          # upload widget, list, download/delete actions
      reports/              # period picker + preset buttons, format picker, generate/download
      settings/             # preferences form, storage info, backup guide
    hooks/                  # useMediaQuery, useDebounce, useTheme (cross-feature only)
    lib/                    # date math (local date helpers), duration formatting, cn()
    services/               # apiClient (fetch wrapper, typed errors), resource endpoints,
                            # upload helper (FormData), report download helper
    types/                  # API DTO types (Project, Task, WorkLog, Attachment,
                            # Paged<T>, ApiError) — mirrors backend serde structs
    utils/                  # small pure helpers (slugify, clamp, id formatting)
    styles/                 # tailwind entry, shadcn CSS variables, dark/light tokens
```

**Rules:** features own their routes, schemas, hooks, and mutations; `components/shared` and `hooks/` are the only cross-feature shared layers; `services/` is the only place that touches `fetch`; no Redux (TanStack Query owns server state — ADR-008).

## 2. Required pages and routes

| Route | Page | Feature |
|---|---|---|
| `/` | Dashboard | dashboard |
| `/projects` | Projects (list + create/edit dialog) | projects |
| `/tasks` | Task list (filter bar, sortable table) | tasks |
| `/tasks/:id` | Task detail (tabs: Overview, Work Logs, Attachments; Git reference fields in Overview) | tasks + work-logs + attachments |
| `/reports` | Report generator | reports |
| `/settings` | Settings | settings |

Navigation: sidebar (Dashboard, Projects, Tasks, Reports, Settings) per `UI_UX_SPECIFICATION.md` UI-001. (The standalone Git integration page was removed in v1.2; Git branch/commit live on tasks.)

## 3. Data strategy (TanStack Query)

Query keys:

| Key | Query | Invalidated by |
|---|---|---|
| `['dashboard']` | GET /api/dashboard | any task/log mutation |
| `['projects', params]` | GET /api/projects | project mutations |
| `['tasks', params]` | GET /api/tasks | task/log mutations |
| `['task', id]` | GET /api/tasks/:id (+ total_minutes) | task/log/attachment mutations for that id |
| `['logs', taskId, range]` | GET /api/tasks/:id/logs | log mutations for that task |
| `['attachments', taskId]` | GET /api/tasks/:id/attachments | attachment mutations |
| `['settings']` | GET /api/settings | settings PUT |

Mutations invalidate via the table above; retry policy: GETs retry once, mutations never auto-retry. `staleTime`: dashboard 30 s, lists 1 min, settings 0.

## 4. Forms and validation

- React Hook Form + Zod for every create/edit form (projects, tasks, work logs, settings).
- Git reference fields: the task Zod schema mirrors SRS FR-008 exactly — `git_branch` 1–100 chars after trimming (pattern `[A-Za-z0-9/._-]`), `commit_hash` strict hex `[0-9a-fA-F]{1,64}` after trimming (OQ-017/ADR-014). Client validation is a UX gate only — the backend remains authoritative (NFR-005); identical rules on both sides prevent wasted requests.
- Zod schemas live in `features/<name>/schemas.ts`; the same schema types drive both `z.infer` form typing and client-side DTO sanity checks of responses (defensive `safeParse` in `services/`).
- Client validation is a UX gate only — the backend is authoritative (NFR-005). 422 `details[]` is rendered next to fields; 409 shows inline conflict copy (e.g., illegal transition, duplicate task number, project has tasks).

## 5. API client

- `services/apiClient.ts`: `request<T>(path, init)` returns typed `T` or throws `ApiError { code, message, details }`. 5xx → toast once + ErrorState; 4xx → surfaced to forms/toasts.
- Uploads: `services/uploads.ts` builds `FormData`, sets no explicit content-type header.
- Downloads/reports: `services/downloads.ts` fetches → `Blob` → object URL → programmatic anchor click; filename from `Content-Disposition`.

## 6. Cross-cutting states

| State | Component | Behavior |
|---|---|---|
| Loading | each view | skeleton blocks (shadcn `Skeleton`) sized to the widget |
| Empty | `EmptyState` | message + primary CTA (e.g., "Create first task") |
| Error | `ErrorState` | `ApiError.message`, retry button for GETs |
| Success | Toaster (shadcn) | short toasts; destructive ops use confirm dialogs first |

Global error boundary catches render errors; an unhandled `ApiError` never blanks a page (views keep last known data, banner offers retry).

## 7. Theme and responsiveness

- Tailwind `darkMode: 'class'`; shadcn CSS variables define tokens (`--background`, `--card`, `--primary`, …); `styles/theme.dark.css` / `theme.light.css` override the token sets. Dark is default; user choice persists in `application_settings.theme` (synced on save, applied from a local mirror for instant paint).
- Breakpoints: ≥1280 full layout (sidebar expanded + 2-column detail); 768–1024 icon-rail sidebar, tables scroll horizontally; <768 stacked cards. NFR-011 targets tablet-up; phone is not a design target.
- Charts: Recharts (weekly activity bar/line on dashboard); fixed height, `ResponsiveContainer`.

## 8. Build and integration

- `vite` dev server on :5173 with `VITE_API_BASE` (default `http://127.0.0.1:8080`); production build served by the backend's static layer, so no separate host is needed in production.
- No SSR/Next.js (baseline decision, ADR-001).
- `tsc --noEmit` + `eslint` in CI of the repo (documentation-phase target; not yet run).
