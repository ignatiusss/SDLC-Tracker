/**
 * Tasks page — full CRUD (Phase 2 brief §6, API-008…012).
 *
 * Table + search + filters (project / status / priority / category) +
 * sorting + create/edit dialog (React Hook Form + Zod) + delete
 * confirmation + row links into the task detail page.
 */
import { useState } from "react";
import { Link } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { ArrowDown, ArrowUp, ListPlus, Pencil, Plus, Search, Trash2 } from "lucide-react";

import {
  createTask,
  deleteTask,
  listProjects,
  listTasks,
  updateTask,
} from "@/services/api";
import type { Project, Task, TaskCreateInput, TaskQueryParams } from "@/types/api";
import {
  PRIORITIES,
  TASK_CATEGORIES,
  TASK_STATUSES,
} from "@/types/api";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogFooter,
  DialogHeader,
} from "@/components/ui/dialog";
import { Field, Input, Select, Textarea } from "@/components/ui/field";
import { useToast } from "@/components/ui/toast";
import { ConfirmDialog } from "@/components/shared/confirm-dialog";
import { EmptyState, ErrorState, LoadingState } from "@/components/shared/page-states";
import {
  PriorityBadge,
  ProgressIndicator,
  StatusBadge,
  statusLabel,
} from "@/components/shared/task-badges";

// ---------------------------------------------------------------------------
// Task form schema — client-side mirror of SRS FR-003 + OQ-017.
// The backend stays authoritative; Zod gives instant feedback in the dialog.
// ---------------------------------------------------------------------------
const datePattern = /^\d{4}-\d{2}-\d{2}$/;

const taskFormSchema = z.object({
  project_id: z.number({ invalid_type_error: "Pick a project." }).int("Must be a project id.").positive("Must be a project id."),
  title: z.string().trim().min(1, "Title is required.").max(200, "Title must be at most 200 characters."),
  doc_url: z
    .string()
    .refine((value) => value === "" || /^https?:\/\/\S+$/.test(value), "Must be an http(s) URL.")
    .optional(),
  git_branch: z
    .string()
    .trim()
    .refine((value) => value === "" || /^[A-Za-z0-9/._-]{1,100}$/.test(value), "Branch: 1–100 characters, letters/digits and / . _ - only.")
    .optional(),
  commit_hash: z
    .string()
    .trim()
    .refine((value) => value === "" || /^[0-9a-fA-F]{1,64}$/.test(value), "Commit hash: strict hex, 1–64 characters.")
    .optional(),
  description: z.string().max(20000, "Must be at most 20000 characters.").optional(),
  category: z.enum(TASK_CATEGORIES),
  priority: z.enum(PRIORITIES),
  status: z.enum(TASK_STATUSES),
  assigned_person: z.string().max(100, "Must be at most 100 characters.").optional(),
  assigned_date: z.string().refine((value) => value === "" || datePattern.test(value), "Format: YYYY-MM-DD").optional(),
  start_date: z.string().refine((value) => value === "" || datePattern.test(value), "Format: YYYY-MM-DD").optional(),
  target_end_date: z.string().refine((value) => value === "" || datePattern.test(value), "Format: YYYY-MM-DD").optional(),
  actual_end_date: z.string().refine((value) => value === "" || datePattern.test(value), "Format: YYYY-MM-DD").optional(),
  progress: z.number().int().min(0, "Must be 0–100.").max(100, "Must be 0–100."),
  result_summary: z.string().max(20000, "Must be at most 20000 characters.").optional(),
  notes_blockers: z.string().max(20000, "Must be at most 20000 characters.").optional(),
});
type TaskFormValues = z.infer<typeof taskFormSchema>;

type SortKey = NonNullable<TaskQueryParams["sort"]>;

export function TasksPage() {
  const queryClient = useQueryClient();
  const { push } = useToast();

  // Filters + sort (all become query params on the list request).
  const [search, setSearch] = useState("");
  const [projectId, setProjectId] = useState("");
  const [status, setStatus] = useState("");
  const [priority, setPriority] = useState("");
  const [category, setCategory] = useState("");
  const [sort, setSort] = useState<SortKey>("updated_at");
  const [order, setOrder] = useState<"asc" | "desc">("desc");

  // Dialog / confirm state.
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Task | null>(null);
  const [deleting, setDeleting] = useState<Task | null>(null);

  // Project options for the filter + form selects (one shared query).
  const projectsQuery = useQuery({
    queryKey: ["projects", "all"],
    queryFn: ({ signal }) => listProjects({ per_page: 100 }, signal),
  });
  const projects: Project[] = projectsQuery.data?.items ?? [];

  const params: TaskQueryParams = {
    search: search || undefined,
    project_id: projectId ? Number(projectId) : undefined,
    status: (status || undefined) as TaskQueryParams["status"],
    priority: (priority || undefined) as TaskQueryParams["priority"],
    category: (category || undefined) as TaskQueryParams["category"],
    sort,
    order,
    per_page: 100,
  };

  const listQuery = useQuery({
    queryKey: ["tasks", params],
    queryFn: ({ signal }) => listTasks(params, signal),
  });

  /** Mutations refresh the task list + dashboard (brief §7). */
  const invalidateTaskData = () => {
    queryClient.invalidateQueries({ queryKey: ["tasks"] });
    queryClient.invalidateQueries({ queryKey: ["dashboard"] });
  };

  const createMutation = useMutation({
    mutationFn: (input: TaskCreateInput) => createTask(input),
    onSuccess: () => {
      push("success", "Task created.");
      setFormOpen(false);
      setEditing(null);
      invalidateTaskData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
    },
  });

  const updateMutation = useMutation({
    mutationFn: ({ id, input }: { id: number; input: TaskCreateInput & { status: Task["status"] } }) =>
      updateTask(id, input),
    onSuccess: () => {
      push("success", "Task updated.");
      setFormOpen(false);
      setEditing(null);
      invalidateTaskData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      invalidateTaskData();
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (id: number) => deleteTask(id),
    onSuccess: () => {
      push("success", "Task deleted.");
      setDeleting(null);
      invalidateTaskData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      setDeleting(null);
    },
  });

  const openCreate = () => {
    setEditing(null);
    setFormOpen(true);
  };
  const openEdit = (task: Task) => {
    setEditing(task);
    setFormOpen(true);
  };

  const items = listQuery.data?.items;

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <h1 className="text-lg font-semibold">Tasks</h1>
        <Button onClick={openCreate} disabled={projects.length === 0}>
          <Plus className="h-4 w-4" /> New task
        </Button>
      </div>

      {/* Toolbar: search + filters + sort. */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative w-full max-w-xs">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search tasks…"
            className="pl-9"
            aria-label="Search tasks"
          />
        </div>
        <Select value={projectId} onChange={(event) => setProjectId(event.target.value)} className="w-40" aria-label="Filter by project">
          <option value="">All projects</option>
          {projects.map((project) => (
            <option key={project.id} value={project.id}>
              {project.name}
            </option>
          ))}
        </Select>
        <Select value={status} onChange={(event) => setStatus(event.target.value)} className="w-36" aria-label="Filter by status">
          <option value="">All statuses</option>
          {TASK_STATUSES.map((statusValue) => (
            <option key={statusValue} value={statusValue}>
              {statusLabel(statusValue)}
            </option>
          ))}
        </Select>
        <Select value={priority} onChange={(event) => setPriority(event.target.value)} className="w-32" aria-label="Filter by priority">
          <option value="">All priorities</option>
          {PRIORITIES.map((priorityValue) => (
            <option key={priorityValue} value={priorityValue}>
              {priorityValue.toLowerCase()}
            </option>
          ))}
        </Select>
        <Select value={category} onChange={(event) => setCategory(event.target.value)} className="w-36" aria-label="Filter by category">
          <option value="">All categories</option>
          {TASK_CATEGORIES.map((categoryValue) => (
            <option key={categoryValue} value={categoryValue}>
              {categoryValue.replace(/_/g, " ").toLowerCase()}
            </option>
          ))}
        </Select>
        <div className="flex items-center gap-1">
          <Select
            value={sort}
            onChange={(event) => setSort(event.target.value as SortKey)}
            className="w-32"
            aria-label="Sort by"
          >
            <option value="updated_at">Updated</option>
            <option value="title">Title</option>
            <option value="priority">Priority</option>
            <option value="status">Status</option>
          </Select>
          <Button
            variant="outline"
            size="icon"
            onClick={() => setOrder(order === "asc" ? "desc" : "asc")}
            aria-label={`Sort order: ${order}`}
            title={order === "asc" ? "Ascending" : "Descending"}
          >
            {order === "asc" ? <ArrowUp className="h-4 w-4" /> : <ArrowDown className="h-4 w-4" />}
          </Button>
        </div>
      </div>

      {/* Table body: loading / error / empty / rows. */}
      {listQuery.isLoading ? (
        <LoadingState label="Loading tasks…" />
      ) : listQuery.isError ? (
        <ErrorState error={listQuery.error} onRetry={() => listQuery.refetch()} />
      ) : items && items.length === 0 ? (
        <EmptyState
          title={search || projectId || status ? "No tasks match your filters." : "No tasks yet."}
          hint={
            search || projectId || status
              ? "Try a different search or clear a filter."
              : projects.length === 0
                ? "Create a project first — tasks always belong to one."
                : "Create your first task to start tracking work."
          }
          action={
            projects.length === 0 ? undefined : (
              <Button variant="secondary" size="sm" onClick={openCreate}>
                <ListPlus className="h-4 w-4" /> Create task
              </Button>
            )
          }
        />
      ) : (
        <Card>
          <CardHeader>
            <CardTitle>
              {listQuery.data?.total ?? 0} task{(listQuery.data?.total ?? 0) === 1 ? "" : "s"}
            </CardTitle>
          </CardHeader>
          <CardContent className="overflow-x-auto p-0">
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b text-left text-xs uppercase tracking-wide text-muted-foreground">
                  <th className="px-4 py-2.5">Task</th>
                  <th className="px-4 py-2.5">Project</th>
                  <th className="px-4 py-2.5">Status</th>
                  <th className="px-4 py-2.5">Priority</th>
                  <th className="w-32 px-4 py-2.5">Progress</th>
                  <th className="px-4 py-2.5">Target</th>
                  <th className="px-4 py-2.5 text-right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {(items ?? []).map((task) => (
                  <tr key={task.id} className="border-b last:border-0 hover:bg-accent/40">
                    <td className="max-w-xs px-4 py-3">
                      <Link
                        to={`/tasks/${task.id}`}
                        className="font-medium text-primary hover:underline"
                      >
                        {task.task_number} · {task.title}
                      </Link>
                    </td>
                    <td className="px-4 py-3">
                      {projects.find((project) => project.id === task.project_id)?.name ??
                        `#${task.project_id}`}
                    </td>
                    <td className="px-4 py-3">
                      <StatusBadge status={task.status} />
                    </td>
                    <td className="px-4 py-3">
                      <PriorityBadge priority={task.priority} />
                    </td>
                    <td className="px-4 py-3">
                      <ProgressIndicator value={task.progress} />
                    </td>
                    <td className="px-4 py-3 text-xs text-muted-foreground">
                      {task.target_end_date ?? "—"}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex justify-end gap-1">
                        <Button
                          variant="ghost"
                          size="icon"
                          onClick={() => openEdit(task)}
                          aria-label={`Edit ${task.task_number}`}
                        >
                          <Pencil className="h-4 w-4" />
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon"
                          className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                          onClick={() => setDeleting(task)}
                          aria-label={`Delete ${task.task_number}`}
                        >
                          <Trash2 className="h-4 w-4" />
                        </Button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </CardContent>
        </Card>
      )}

      {/* Create / edit dialog. Remounts per target via key. */}
      <TaskFormDialog
        key={editing?.id ?? "new"}
        open={formOpen}
        task={editing}
        projects={projects}
        onClose={() => {
          setFormOpen(false);
          setEditing(null);
        }}
        onSubmit={(input) => {
          if (editing) updateMutation.mutate({ id: editing.id, input });
          else createMutation.mutate(input);
        }}
        busy={createMutation.isPending || updateMutation.isPending}
      />

      <ConfirmDialog
        open={deleting !== null}
        title={`Delete ${deleting?.task_number}?`}
        body={`"${deleting?.title}" and any work logs / attachments on it are removed permanently.`}
        busy={deleteMutation.isPending}
        onConfirm={() => {
          if (deleting) deleteMutation.mutate(deleting.id);
        }}
        onCancel={() => setDeleting(null)}
      />
    </div>
  );
}

// ---------------------------------------------------------------------------
// Task create / edit dialog (React Hook Form + Zod)
// ---------------------------------------------------------------------------
/**
 * Task create / edit dialog (React Hook Form + Zod). Exported so the
 * task detail page reuses the exact same form.
 */
export function TaskFormDialog({
  open,
  task,
  projects,
  onClose,
  onSubmit,
  busy,
}: {
  open: boolean;
  task: Task | null;
  projects: Project[];
  onClose: () => void;
  onSubmit: (input: TaskCreateInput & { status: Task["status"] }) => void;
  busy: boolean;
}) {
  const isEditing = task !== null;

  const form = useForm<TaskFormValues>({
    resolver: zodResolver(taskFormSchema),
    defaultValues: {
      project_id: task?.project_id ?? Number(projects[0]?.id ?? 0),
      title: task?.title ?? "",
      doc_url: task?.doc_url ?? "",
      git_branch: task?.git_branch ?? "",
      commit_hash: task?.commit_hash ?? "",
      description: task?.description ?? "",
      category: task?.category ?? "FEATURE",
      priority: task?.priority ?? "MEDIUM",
      status: task?.status ?? "TODO",
      assigned_person: task?.assigned_person ?? "",
      assigned_date: task?.assigned_date ?? "",
      start_date: task?.start_date ?? "",
      target_end_date: task?.target_end_date ?? "",
      actual_end_date: task?.actual_end_date ?? "",
      progress: task?.progress ?? 0,
      result_summary: task?.result_summary ?? "",
      notes_blockers: task?.notes_blockers ?? "",
    },
  });

  const handleSubmit = form.handleSubmit((values) => {
    const blankToUndefined = (value: string) => (value === "" ? undefined : value);
    const base = {
      project_id: values.project_id,
      title: values.title,
      doc_url: blankToUndefined(values.doc_url ?? ""),
      git_branch: blankToUndefined(values.git_branch ?? ""),
      commit_hash: blankToUndefined(values.commit_hash ?? ""),
      description: blankToUndefined(values.description ?? ""),
      category: values.category,
      priority: values.priority,
      assigned_person: blankToUndefined(values.assigned_person ?? ""),
      assigned_date: blankToUndefined(values.assigned_date ?? ""),
      start_date: blankToUndefined(values.start_date ?? ""),
      target_end_date: blankToUndefined(values.target_end_date ?? ""),
      actual_end_date: blankToUndefined(values.actual_end_date ?? ""),
      progress: values.progress,
      result_summary: blankToUndefined(values.result_summary ?? ""),
      notes_blockers: blankToUndefined(values.notes_blockers ?? ""),
    };
    // Create: the backend forces status TODO (SRS FR-003) — send it anyway.
    const input = isEditing
      ? { ...base, status: values.status }
      : { ...base, status: "TODO" as const };
    onSubmit(input);
  });

  const dateInput = (name: keyof TaskFormValues, label: string) => (
    <Field label={label} error={form.formState.errors[name]?.message}>
      <Input type="date" {...form.register(name)} />
    </Field>
  );

  return (
    <Dialog open={open} onClose={onClose} className="max-w-2xl">
      <DialogHeader
        title={isEditing ? `Edit ${task?.task_number}` : "New task"}
        description={
          isEditing
            ? "Status changes follow the SDLC lifecycle; the backend rejects illegal transitions (409)."
            : "New tasks start as TODO (SRS FR-003)."
        }
      />
      <form onSubmit={handleSubmit} className="max-h-[70vh] space-y-4 overflow-y-auto pr-1" noValidate>
        <div className="grid grid-cols-2 gap-4">
          <Field label="Project *" error={form.formState.errors.project_id?.message}>
            <Select
              {...form.register("project_id", { valueAsNumber: true })}
              className="w-full"
            >
              {projects.map((project) => (
                <option key={project.id} value={project.id}>
                  {project.name}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Status" error={form.formState.errors.status?.message}>
            <Select
              {...form.register("status")}
              className="w-full"
              disabled={!isEditing}
              title={isEditing ? undefined : "New tasks always start as TODO"}
            >
              {TASK_STATUSES.map((statusValue) => (
                <option key={statusValue} value={statusValue}>
                  {statusLabel(statusValue)}
                </option>
              ))}
            </Select>
          </Field>
        </div>

        <Field label="Title *" error={form.formState.errors.title?.message}>
          <Input {...form.register("title")} placeholder="What needs to be done?" />
        </Field>

        <div className="grid grid-cols-2 gap-4">
          <Field label="Category" error={form.formState.errors.category?.message}>
            <Select {...form.register("category")} className="w-full">
              {TASK_CATEGORIES.map((categoryValue) => (
                <option key={categoryValue} value={categoryValue}>
                  {categoryValue.replace(/_/g, " ").toLowerCase()}
                </option>
              ))}
            </Select>
          </Field>
          <Field label="Priority" error={form.formState.errors.priority?.message}>
            <Select {...form.register("priority")} className="w-full">
              {PRIORITIES.map((priorityValue) => (
                <option key={priorityValue} value={priorityValue}>
                  {priorityValue.toLowerCase()}
                </option>
              ))}
            </Select>
          </Field>
        </div>

        <Field label="Description" error={form.formState.errors.description?.message}>
          <Textarea {...form.register("description")} />
        </Field>

        <div className="grid grid-cols-2 gap-4">
          <Field label="Git branch (reference)" error={form.formState.errors.git_branch?.message}>
            <Input
              {...form.register("git_branch")}
              placeholder="feature/login"
              title="Manual reference only — the app never runs Git commands."
            />
          </Field>
          <Field label="Commit hash (reference)" error={form.formState.errors.commit_hash?.message}>
            <Input
              {...form.register("commit_hash")}
              placeholder="9f2c1ab"
              title="Strict hex, 1–64 characters (OQ-017). Blank = none."
            />
          </Field>
        </div>

        <div className="grid grid-cols-2 gap-4">
          <Field label="Documentation URL" error={form.formState.errors.doc_url?.message}>
            <Input
              {...form.register("doc_url")}
              placeholder="https://wiki.example.com/task"
            />
          </Field>
          <Field label="Assigned to" error={form.formState.errors.assigned_person?.message}>
            <Input {...form.register("assigned_person")} placeholder="Name" />
          </Field>
        </div>

        <div className="grid grid-cols-2 gap-4">
          {dateInput("assigned_date", "Assigned date")}
          {dateInput("start_date", "Start date")}
          {dateInput("target_end_date", "Target end date")}
          {dateInput("actual_end_date", "Actual end date")}
        </div>

        <Field label={`Progress: ${Number(form.watch("progress") ?? 0)}%`} error={form.formState.errors.progress?.message}>
          <Input
            type="number"
            min={0}
            max={100}
            {...form.register("progress", { valueAsNumber: true })}
          />
        </Field>

        <Field label="Result / implementation summary" error={form.formState.errors.result_summary?.message}>
          <Textarea {...form.register("result_summary")} />
        </Field>
        <Field label="Notes / blockers" error={form.formState.errors.notes_blockers?.message}>
          <Textarea {...form.register("notes_blockers")} />
        </Field>

        <DialogFooter>
          <Button type="button" variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" disabled={busy || projects.length === 0}>
            {busy ? "Saving…" : isEditing ? "Save changes" : "Create task"}
          </Button>
        </DialogFooter>
      </form>
    </Dialog>
  );
}
