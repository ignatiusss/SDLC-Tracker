/**
 * API client — the ONLY place in the app that talks HTTP.
 *
 * Every page/feature imports these functions; nothing else touches
 * `fetch`. That means: one base-URL config, one error handling path,
 * and a single point to add retries/logging later.
 *
 * The frontend never touches SQLite or Git directly (docs/PRD.md §5) —
 * all data flows through this client → the Rust backend.
 */
import type {
  ApiErrorResponse,
  Attachment,
  ConfigResponse,
  DashboardResponse,
  HealthResponse,
  Paged,
  Project,
  ProjectInput,
  ProjectQueryParams,
  SettingsInput,
  SettingsResponse,
  Task,
  TaskCreateInput,
  TaskQueryParams,
  TaskUpdateInput,
  WorkLog,
  WorkLogCreateInput,
  WorkLogUpdateInput,
} from "@/types/api";

/** Where the Rust backend lives. Settable via .env (VITE_API_BASE). */
export const API_BASE: string =
  import.meta.env.VITE_API_BASE ?? "http://127.0.0.1:3000";

/**
 * Thrown for any failed request; carries the HTTP status +, when the
 * backend returned its standard error envelope, the list of field-level
 * problems (422 VALIDATION_ERROR) so forms can show them per field.
 */
export class ApiError extends Error {
  readonly status: number;
  /** Error-envelope code, e.g. "VALIDATION_ERROR" / "NOT_FOUND". */
  readonly code: string;
  /** Field-level problems from a 422 response (empty otherwise). */
  readonly details: Array<{ field: string; reason: string }>;

  constructor(status: number, code: string, message: string, details: Array<{ field: string; reason: string }>) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.details = details;
  }
}

/** Small fetch wrapper: JSON in / JSON out, throws `ApiError` on non-2xx. */
async function request<T>(method: string, path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  const response = await fetch(`${API_BASE}${path}`, {
    method,
    signal,
    headers: {
      Accept: "application/json",
      ...(body !== undefined ? { "Content-Type": "application/json" } : {}),
    },
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });

  if (!response.ok) {
    // Try to read the standard error envelope; fall back to the status text.
    let detail = `HTTP ${response.status}`;
    let code = "UNKNOWN";
    let fieldErrors: Array<{ field: string; reason: string }> = [];
    try {
      const parsed = (await response.json()) as ApiErrorResponse;
      code = parsed.error?.code ?? "UNKNOWN";
      if (parsed.error?.message) detail = parsed.error.message;
      fieldErrors = parsed.error?.details ?? [];
    } catch {
      /* body was not JSON — keep the generic message */
    }
    throw new ApiError(response.status, code, detail, fieldErrors);
  }

  // 204 No Content (DELETE endpoints) has no body.
  if (response.status === 204) {
    return undefined as T;
  }
  return (await response.json()) as T;
}

/** Turn a `TaskQueryParams`/`ProjectQueryParams` object into a query string. */
function toQueryString(params: Record<string, unknown>): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== "") {
      search.set(key, String(value));
    }
  }
  const encoded = search.toString();
  return encoded ? `?${encoded}` : "";
}

// ---------------------------------------------------------------------------
// Phase 1 endpoints
// ---------------------------------------------------------------------------

/** `GET /api/health` — the dashboard connection indicator calls this. */
export function getHealth(signal?: AbortSignal) {
  return request<HealthResponse>("GET", "/api/health", undefined, signal);
}

/** `GET /api/config` — API-001 (application + storage + limit info). */
export function getConfig(signal?: AbortSignal) {
  return request<ConfigResponse>("GET", "/api/config", undefined, signal);
}

// ---------------------------------------------------------------------------
// Phase 2 — Projects (API-003…007)
// ---------------------------------------------------------------------------

/** `GET /api/projects` — list with search/filter/sort/pagination. */
export function listProjects(params: ProjectQueryParams, signal?: AbortSignal) {
  return request<Paged<Project>>("GET", `/api/projects${toQueryString(params as Record<string, unknown>)}`, undefined, signal);
}

/** `GET /api/projects/:id` — 200 or 404. */
export function getProject(id: number, signal?: AbortSignal) {
  return request<Project>("GET", `/api/projects/${id}`, undefined, signal);
}

/** `POST /api/projects` — 201 with the created row, or 409 on duplicate name. */
export function createProject(input: ProjectInput) {
  return request<Project>("POST", "/api/projects", input);
}

/** `PUT /api/projects/:id` — 200 with the updated row. */
export function updateProject(id: number, input: ProjectInput) {
  return request<Project>("PUT", `/api/projects/${id}`, input);
}

/** `DELETE /api/projects/:id` — 204, or 409 PROJECT_HAS_TASKS, or 404. */
export function deleteProject(id: number) {
  return request<void>("DELETE", `/api/projects/${id}`);
}

// ---------------------------------------------------------------------------
// Phase 2 — Tasks (API-008…012)
// ---------------------------------------------------------------------------

/** `GET /api/tasks` — list with search/filter/sort/pagination. */
export function listTasks(params: TaskQueryParams, signal?: AbortSignal) {
  return request<Paged<Task>>("GET", `/api/tasks${toQueryString(params as Record<string, unknown>)}`, undefined, signal);
}

/** `GET /api/tasks/:id` — 200 or 404. */
export function getTask(id: number, signal?: AbortSignal) {
  return request<Task>("GET", `/api/tasks/${id}`, undefined, signal);
}

/** `POST /api/tasks` — 201 with the created row. */
export function createTask(input: TaskCreateInput) {
  return request<Task>("POST", "/api/tasks", input);
}

/** `PUT /api/tasks/:id` — 200 with the updated row; 409 on illegal status transition. */
export function updateTask(id: number, input: TaskUpdateInput) {
  return request<Task>("PUT", `/api/tasks/${id}`, input);
}

/** `DELETE /api/tasks/:id` — 204; its work logs / attachments cascade. */
export function deleteTask(id: number) {
  return request<void>("DELETE", `/api/tasks/${id}`);
}

// ---------------------------------------------------------------------------
// Phase 2 — Dashboard + Settings (API-002, API-025/026)
// ---------------------------------------------------------------------------

/** `GET /api/dashboard` — all KPIs computed server-side (SRS FR-001). */
export function getDashboard(signal?: AbortSignal) {
  return request<DashboardResponse>("GET", "/api/dashboard", undefined, signal);
}

/** `GET /api/settings` — stored settings merged over the defaults. */
export function getSettings(signal?: AbortSignal) {
  return request<SettingsResponse>("GET", "/api/settings", undefined, signal);
}

/** `PUT /api/settings` — persists to SQLite; invalid values → 422. */
export function updateSettings(input: SettingsInput) {
  return request<SettingsResponse>("PUT", "/api/settings", input);
}

// ---------------------------------------------------------------------------
// Phase 3 — Work Logs (API-013…016)
// ---------------------------------------------------------------------------

/** `GET /api/tasks/:id/logs` — per-task history, period-filterable. */
export function listWorkLogs(
  taskId: number,
  params: { from?: string; to?: string; sort?: "activity_date" | "created_at"; order?: "asc" | "desc" } = {},
  signal?: AbortSignal,
) {
  const query = toQueryString({
    from: params.from,
    to: params.to,
    sort: params.sort,
    order: params.order,
  });
  return request<Paged<WorkLog>>(
    "GET",
    `/api/tasks/${taskId}/logs${query}`,
    undefined,
    signal,
  );
}

/** `POST /api/tasks/:id/logs` — 201 with the created row. */
export function createWorkLog(taskId: number, input: WorkLogCreateInput) {
  return request<WorkLog>("POST", `/api/tasks/${taskId}/logs`, input);
}

/** `PUT /api/logs/:id` — 200 with the updated row; 422 if task_id is sent. */
export function updateWorkLog(logId: number, input: WorkLogUpdateInput) {
  return request<WorkLog>("PUT", `/api/logs/${logId}`, input);
}

/** `DELETE /api/logs/:id` — 204. */
export function deleteWorkLog(logId: number) {
  return request<void>("DELETE", `/api/logs/${logId}`);
}

// ---------------------------------------------------------------------------
// Phase 3 — Attachments (API-017…020)
// ---------------------------------------------------------------------------

/** `GET /api/tasks/:id/attachments` — the task's (≤20) attachment rows. */
export function listAttachments(taskId: number, signal?: AbortSignal) {
  return request<Attachment[]>(
    "GET",
    `/api/tasks/${taskId}/attachments`,
    undefined,
    signal,
  );
}

/**
 * `POST /api/tasks/:id/attachments` — multipart upload.
 * The browser sets the multipart boundary; we only attach the file.
 */
export async function uploadAttachment(
  taskId: number,
  file: File,
  signal?: AbortSignal,
): Promise<Attachment> {
  const form = new FormData();
  form.append("file", file);

  const response = await fetch(`${API_BASE}/api/tasks/${taskId}/attachments`, {
    method: "POST",
    body: form, // NO content-type header: the browser sets it with the boundary
    signal,
  });

  if (!response.ok) {
    // Same error envelope as the JSON requests (413/415/409/422/500).
    let detail = `HTTP ${response.status}`;
    let code = "UNKNOWN";
    try {
      const parsed = (await response.json()) as ApiErrorResponse;
      code = parsed.error?.code ?? "UNKNOWN";
      if (parsed.error?.message) detail = parsed.error.message;
    } catch {
      /* keep the generic message */
    }
    throw new ApiError(response.status, code, detail, []);
  }
  return (await response.json()) as Attachment;
}

/**
 * `GET /api/attachments/:id` — download. Returns a temporary object URL
 * (call `URL.revokeObjectUrl` on the caller's link after the click).
 */
export async function downloadAttachmentUrl(id: number): Promise<string> {
  const response = await fetch(`${API_BASE}/api/attachments/${id}`);
  if (!response.ok) {
    let detail = `HTTP ${response.status}`;
    try {
      const parsed = (await response.json()) as ApiErrorResponse;
      if (parsed.error?.message) detail = parsed.error.message;
    } catch {
      /* keep the generic message */
    }
    throw new ApiError(response.status, "DOWNLOAD_FAILED", detail, []);
  }
  const blob = await response.blob();
  return URL.createObjectURL(blob);
}

/** `DELETE /api/attachments/:id` — 204 (row + file, best effort). */
export function deleteAttachment(attachmentId: number) {
  return request<void>("DELETE", `/api/attachments/${attachmentId}`);
}

// ---------------------------------------------------------------------------
// Phase 4 — Reports (API-022…024 + the JSON preview)
// ---------------------------------------------------------------------------

/** Report range parameters: inclusive dates, `YYYY-MM-DD`. */
export interface ReportRangeParams {
  from?: string;
  to?: string;
}

function reportQuery(params: ReportRangeParams): string {
  return toQueryString(params as Record<string, unknown>);
}

/** `GET /api/reports/summary` — the preview data set (JSON, not a file). */
export function getReportSummary(params: ReportRangeParams, signal?: AbortSignal) {
  return request<import("@/types/api").ReportData>(
    "GET",
    `/api/reports/summary${reportQuery(params)}`,
    undefined,
    signal,
  );
}

/**
 * Download one report format. Resolves to the file's Blob; the filename
 * comes from the `Content-Disposition` header (UI-019), with a computed
 * fallback. The caller triggers the save with an object URL.
 */
export async function downloadReport(
  format: "markdown" | "excel" | "pdf",
  params: ReportRangeParams,
  signal?: AbortSignal,
): Promise<{ blob: Blob; filename: string }> {
  const response = await fetch(`${API_BASE}/api/reports/${format}${reportQuery(params)}`, {
    signal,
  });
  if (!response.ok) {
    let detail = `HTTP ${response.status}`;
    let code = "UNKNOWN";
    try {
      const parsed = (await response.json()) as ApiErrorResponse;
      code = parsed.error?.code ?? "UNKNOWN";
      if (parsed.error?.message) detail = parsed.error.message;
    } catch {
      /* keep the generic message */
    }
    throw new ApiError(response.status, code, detail, []);
  }
  const blob = await response.blob();
  const disposition = response.headers.get("content-disposition") ?? "";
  const match = /filename="([^"]+)"/.exec(disposition);
  const fallback = `sdlc-report_${params.from ?? "unknown"}_${params.to ?? "unknown"}.${
    format === "excel" ? "xlsx" : format === "markdown" ? "md" : "pdf"
  }`;
  return { blob, filename: match?.[1] ?? fallback };
}

/** Trigger a browser download of a Blob, with the given filename. */
export function saveBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  link.remove();
  URL.revokeObjectURL(url);
}
