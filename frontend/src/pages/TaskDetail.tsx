/**
 * Task detail page — full task record with Git references, dates,
 * progress, and edit / delete actions (Phase 2 brief §6 "Task detail
 * page", API-010/012).
 */
import { useState, type ReactNode } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowLeft, Pencil, Trash2 } from "lucide-react";

import { deleteTask, getTask, listProjects, updateTask } from "@/services/api";
import type { Project, Task } from "@/types/api";
import { TaskFormDialog } from "@/pages/Tasks";
import type { TaskCreateInput } from "@/types/api";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { useToast } from "@/components/ui/toast";
import { ConfirmDialog } from "@/components/shared/confirm-dialog";
import { ErrorState, LoadingState } from "@/components/shared/page-states";
import {
  PriorityBadge,
  ProgressIndicator,
  StatusBadge,
} from "@/components/shared/task-badges";
import { WorkLogSection } from "@/components/shared/work-log-section";
import { AttachmentsSection } from "@/components/shared/attachments-section";

/** Format an ISO timestamp for display (local, short form). */
function displayTime(iso: string): string {
  const date = new Date(iso);
  return Number.isNaN(date.getTime())
    ? iso
    : date.toLocaleString(undefined, {
        year: "numeric",
        month: "short",
        day: "numeric",
        hour: "2-digit",
        minute: "2-digit",
      });
}

/** One labelled value cell for the detail grid. */
function DetailCell({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt className="text-xs uppercase tracking-wide text-muted-foreground">{label}</dt>
      <dd className="mt-0.5 text-sm">{children}</dd>
    </div>
  );
}

export function TaskDetailPage() {
  const { taskId } = useParams<{ taskId: string }>();
  const id = Number(taskId ?? 0);
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { push } = useToast();

  const [editOpen, setEditOpen] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  const taskQuery = useQuery({
    queryKey: ["tasks", "detail", id],
    queryFn: ({ signal }) => getTask(id, signal),
    enabled: id > 0,
  });
  const projectsQuery = useQuery({
    queryKey: ["projects", "all"],
    queryFn: ({ signal }) => listProjects({ per_page: 100 }, signal),
  });

  const updateMutation = useMutation({
    mutationFn: (input: TaskCreateInput & { status: Task["status"] }) =>
      updateTask(id, input),
    onSuccess: () => {
      push("success", "Task updated.");
      setEditOpen(false);
      queryClient.invalidateQueries({ queryKey: ["tasks"] });
      queryClient.invalidateQueries({ queryKey: ["dashboard"] });
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      // An illegal status transition (409) changed nothing, but the form's
      // local values may now disagree with the server — refresh it.
      queryClient.invalidateQueries({ queryKey: ["tasks", "detail", id] });
    },
  });

  const deleteMutation = useMutation({
    mutationFn: () => deleteTask(id),
    onSuccess: () => {
      push("success", "Task deleted.");
      navigate("/tasks");
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
    },
  });

  if (taskQuery.isLoading) return <LoadingState label="Loading task…" />;
  if (taskQuery.isError || !taskQuery.data) {
    const gone = (taskQuery.error as { status?: number } | undefined)?.status === 404;
    return (
      <div className="space-y-4">
        <Button variant="ghost" size="sm" onClick={() => navigate("/tasks")}>
          <ArrowLeft className="h-4 w-4" /> Back to tasks
        </Button>
        {gone ? (
          <ErrorState
            error={new Error(`Task #${id} was not found — it may have been deleted.`)}
            onRetry={() => taskQuery.refetch()}
          />
        ) : (
          <ErrorState error={taskQuery.error} onRetry={() => taskQuery.refetch()} />
        )}
      </div>
    );
  }

  const task = taskQuery.data;
  const project: Project | undefined =
    (projectsQuery.data?.items ?? []).find((candidate) => candidate.id === task.project_id);

  return (
    <div className="space-y-4">
      {/* Breadcrumb + actions. */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-3">
          <Button variant="ghost" size="sm" onClick={() => navigate("/tasks")}>
            <ArrowLeft className="h-4 w-4" /> Tasks
          </Button>
          <h1 className="text-lg font-semibold">
            {task.task_number} · {task.title}
          </h1>
        </div>
        <div className="flex gap-2">
          <Button variant="secondary" size="sm" onClick={() => setEditOpen(true)}>
            <Pencil className="h-4 w-4" /> Edit
          </Button>
          <Button
            variant="destructive"
            size="sm"
            onClick={() => setConfirmDelete(true)}
            aria-busy={deleteMutation.isPending}
          >
            <Trash2 className="h-4 w-4" /> {deleteMutation.isPending ? "Deleting…" : "Delete"}
          </Button>
        </div>
      </div>

      {/* Status / priority / progress strip. */}
      <Card>
        <CardContent className="flex flex-wrap items-center gap-6">
          <StatusBadge status={task.status} />
          <PriorityBadge priority={task.priority} />
          <div className="min-w-40 flex-1">
            <ProgressIndicator value={task.progress} />
          </div>
        </CardContent>
      </Card>

      {/* The full record, grouped. */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Task</CardTitle>
          </CardHeader>
          <CardContent>
            <dl className="grid grid-cols-2 gap-x-4 gap-y-4">
              <DetailCell label="Project">
                {project ? (
                  <Link to="/projects" className="text-primary hover:underline">
                    {project.name}
                  </Link>
                ) : (
                  <span className="text-muted-foreground">#{task.project_id}</span>
                )}
              </DetailCell>
              <DetailCell label="Category">{task.category.replace(/_/g, " ").toLowerCase()}</DetailCell>
              <DetailCell label="Assigned to">{task.assigned_person || "—"}</DetailCell>
              <DetailCell label="Assigned date">{task.assigned_date ?? "—"}</DetailCell>
              <DetailCell label="Start date">{task.start_date ?? "—"}</DetailCell>
              <DetailCell label="Target end date">{task.target_end_date ?? "—"}</DetailCell>
              <DetailCell label="Actual end date">{task.actual_end_date ?? "—"}</DetailCell>
              <DetailCell label="Documentation">
                {task.doc_url ? (
                  <a
                    href={task.doc_url}
                    target="_blank"
                    rel="noreferrer noopener"
                    className="text-primary hover:underline"
                  >
                    {task.doc_url}
                  </a>
                ) : (
                  "—"
                )}
              </DetailCell>
              <DetailCell label="Created">{displayTime(task.created_at)}</DetailCell>
              <DetailCell label="Updated">{displayTime(task.updated_at)}</DetailCell>
            </dl>
            {task.description ? (
              <div className="mt-4">
                <p className="text-xs uppercase tracking-wide text-muted-foreground">
                  Description
                </p>
                <p className="mt-1 whitespace-pre-wrap text-sm">{task.description}</p>
              </div>
            ) : null}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Git references</CardTitle>
          </CardHeader>
          <CardContent>
            <p className="mb-4 text-xs text-muted-foreground">
              Manual reference fields — the tracker never connects to a Git
              repository or runs Git commands (v1.2 requirement).
            </p>
            <dl className="space-y-4">
              <div className="grid grid-cols-2 gap-4">
                <DetailCell label="Branch">
                  {task.git_branch ? (
                    <code className="rounded bg-muted px-1.5 py-0.5 text-xs">{task.git_branch}</code>
                  ) : (
                    "—"
                  )}
                </DetailCell>
                <DetailCell label="Commit hash">
                  {task.commit_hash ? (
                    <code className="rounded bg-muted px-1.5 py-0.5 text-xs">{task.commit_hash}</code>
                  ) : (
                    "—"
                  )}
                </DetailCell>
              </div>
              {task.result_summary ? (
                <div>
                  <p className="text-xs uppercase tracking-wide text-muted-foreground">
                    Result / implementation summary
                  </p>
                  <p className="mt-1 whitespace-pre-wrap text-sm">{task.result_summary}</p>
                </div>
              ) : null}
              {task.notes_blockers ? (
                <div>
                  <p className="text-xs uppercase tracking-wide text-muted-foreground">
                    Notes / blockers
                  </p>
                  <p className="mt-1 whitespace-pre-wrap text-sm">{task.notes_blockers}</p>
                </div>
              ) : null}
            </dl>
          </CardContent>
        </Card>
      </div>

      {/* Phase 3: work log + attachments (brief §5/§6). */}
      <div className="grid gap-4 lg:grid-cols-2">
        <WorkLogSection taskId={task.id} />
        <AttachmentsSection taskId={task.id} />
      </div>

      {/* Reuse the exact create/edit form from the list page. */}
      <TaskFormDialog
        key={task.id}
        open={editOpen}
        task={task}
        projects={projectsQuery.data?.items ?? []}
        onClose={() => setEditOpen(false)}
        onSubmit={(input) => updateMutation.mutate(input)}
        busy={updateMutation.isPending}
      />

      <ConfirmDialog
        open={confirmDelete}
        title={`Delete ${task.task_number}?`}
        body={`"${task.title}" and any work logs / attachments on it are removed permanently.`}
        busy={deleteMutation.isPending}
        onConfirm={() => deleteMutation.mutate()}
        onCancel={() => setConfirmDelete(false)}
      />
    </div>
  );
}
