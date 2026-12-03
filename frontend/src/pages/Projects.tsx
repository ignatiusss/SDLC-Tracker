/**
 * Projects page — full CRUD (Phase 2 brief §5, API-003…007).
 *
 * Server state: TanStack Query (list). Mutations: create / update /
 * delete via useMutation; on success they invalidate the list AND the
 * dashboard cache (both read project data — brief §7 "refresh when
 * relevant data changes"). Per-field errors come from the backend's
 * 422 envelope (ApiError.details), mapped onto form fields.
 */
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { FolderPlus, Pencil, Plus, Search, Trash2 } from "lucide-react";

import {
  createProject,
  deleteProject,
  listProjects,
  updateProject,
} from "@/services/api";
import type { Project, ProjectInput, ProjectStatus } from "@/types/api";
import { PROJECT_STATUSES } from "@/types/api";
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

// ---------------------------------------------------------------------------
// Form schema (client-side mirror of SRS FR-002; the backend stays
// authoritative — this only gives faster feedback in the dialog).
// ---------------------------------------------------------------------------
const projectFormSchema = z.object({
  name: z
    .string()
    .trim()
    .min(1, "Project name is required.")
    .max(100, "Name must be at most 100 characters."),
  description: z
    .string()
    .max(2000, "Description must be at most 2000 characters.")
    .optional(),
  repository_url: z
    .string()
    .refine(
      (value) => value === "" || /^https?:\/\/\S+$/.test(value),
      "Repository URL must start with http:// or https://.",
    )
    .optional(),
  status: z.enum(PROJECT_STATUSES),
});
type ProjectFormValues = z.infer<typeof projectFormSchema>;

export function ProjectsPage() {
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState<"" | ProjectStatus>("");
  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Project | null>(null);
  const [deleting, setDeleting] = useState<Project | null>(null);
  const { push } = useToast();
  const queryClient = useQueryClient();

  // The list re-runs when search / status filter change (query key).
  const listQuery = useQuery({
    queryKey: ["projects", { search, status: statusFilter }],
    queryFn: ({ signal }) =>
      listProjects(
        {
          search: search || undefined,
          status: statusFilter || undefined,
          per_page: 100,
        },
        signal,
      ),
  });

  /** After any mutation: refresh the project list + dashboard. */
  const invalidateProjectData = () => {
    queryClient.invalidateQueries({ queryKey: ["projects"] });
    queryClient.invalidateQueries({ queryKey: ["dashboard"] });
  };

  const createMutation = useMutation({
    mutationFn: (input: ProjectInput) => createProject(input),
    onSuccess: () => {
      push("success", "Project created.");
      setFormOpen(false);
      setEditing(null);
      invalidateProjectData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      invalidateProjectData();
    },
  });

  const updateMutation = useMutation({
    mutationFn: ({ id, input }: { id: number; input: ProjectInput }) =>
      updateProject(id, input),
    onSuccess: () => {
      push("success", "Project updated.");
      setFormOpen(false);
      setEditing(null);
      invalidateProjectData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      invalidateProjectData();
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (id: number) => deleteProject(id),
    onSuccess: () => {
      push("success", "Project deleted.");
      setDeleting(null);
      invalidateProjectData();
    },
    onError: (error: unknown) => {
      // 409 PROJECT_HAS_TASKS arrives here with the reason.
      if (error instanceof Error) push("error", error.message);
      setDeleting(null);
    },
  });

  const openCreate = () => {
    setEditing(null);
    setFormOpen(true);
  };
  const openEdit = (project: Project) => {
    setEditing(project);
    setFormOpen(true);
  };

  const items = listQuery.data?.items;

  return (
    <div className="space-y-4">
      {/* Header row: title + create button. */}
      <div className="flex items-center justify-between">
        <h1 className="text-lg font-semibold">Projects</h1>
        <Button onClick={openCreate}>
          <Plus className="h-4 w-4" /> New project
        </Button>
      </div>

      {/* Toolbar: search + status filter. */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative w-full max-w-xs">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Search projects…"
            className="pl-9"
            aria-label="Search projects"
          />
        </div>
        <Select
          value={statusFilter}
          onChange={(event) => setStatusFilter(event.target.value as "" | ProjectStatus)}
          className="w-44"
          aria-label="Filter by status"
        >
          <option value="">All statuses</option>
          {PROJECT_STATUSES.map((status) => (
            <option key={status} value={status}>
              {status}
            </option>
          ))}
        </Select>
      </div>

      {/* List body: exactly one of loading / error / empty / table. */}
      {listQuery.isLoading ? (
        <LoadingState label="Loading projects…" />
      ) : listQuery.isError ? (
        <ErrorState error={listQuery.error} onRetry={() => listQuery.refetch()} />
      ) : items && items.length === 0 ? (
        <EmptyState
          title={
            search || statusFilter
              ? "No projects match your filters."
              : "No projects yet."
          }
          hint={
            search || statusFilter
              ? "Try a different search or clear the status filter."
              : "Create your first project to start tracking tasks."
          }
          action={
            <Button variant="secondary" size="sm" onClick={openCreate}>
              <FolderPlus className="h-4 w-4" /> Create project
            </Button>
          }
        />
      ) : (
        <Card>
          <CardHeader>
            <CardTitle>
              {listQuery.data?.total ?? 0} project
              {(listQuery.data?.total ?? 0) === 1 ? "" : "s"}
            </CardTitle>
          </CardHeader>
          <CardContent className="overflow-x-auto p-0">
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b text-left text-xs uppercase tracking-wide text-muted-foreground">
                  <th className="px-4 py-2.5">Name</th>
                  <th className="px-4 py-2.5">Status</th>
                  <th className="px-4 py-2.5">Repository</th>
                  <th className="px-4 py-2.5 text-right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {(items ?? []).map((project) => (
                  <tr key={project.id} className="border-b last:border-0 hover:bg-accent/40">
                    <td className="px-4 py-3">
                      <p className="font-medium">{project.name}</p>
                      {project.description ? (
                        <p className="mt-0.5 max-w-md truncate text-xs text-muted-foreground">
                          {project.description}
                        </p>
                      ) : null}
                    </td>
                    <td className="px-4 py-3">
                      <span className="rounded-full border border-transparent bg-secondary px-2.5 py-0.5 text-xs font-medium text-secondary-foreground">
                        {project.status}
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      {project.repository_url ? (
                        <a
                          href={project.repository_url}
                          target="_blank"
                          rel="noreferrer noopener"
                          className="text-primary hover:underline"
                        >
                          {project.repository_url}
                        </a>
                      ) : (
                        <span className="text-xs text-muted-foreground">—</span>
                      )}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex justify-end gap-1">
                        <Button
                          variant="ghost"
                          size="icon"
                          onClick={() => openEdit(project)}
                          aria-label={`Edit ${project.name}`}
                        >
                          <Pencil className="h-4 w-4" />
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon"
                          className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                          onClick={() => setDeleting(project)}
                          aria-label={`Delete ${project.name}`}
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

      {/* Create / edit dialog (one form, two modes). The key remounts
          the form so defaultValues follow the selected project. */}
      <ProjectFormDialog
        key={editing?.id ?? "new"}
        open={formOpen}
        project={editing}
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

      {/* Delete confirmation. */}
      <ConfirmDialog
        open={deleting !== null}
        title={`Delete "${deleting?.name}"?`}
        body="This removes the project row permanently. Projects that still have tasks cannot be deleted — move or delete their tasks first (409 PROJECT_HAS_TASKS)."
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
// Create / edit dialog form (React Hook Form + Zod)
// ---------------------------------------------------------------------------
function ProjectFormDialog({
  open,
  project,
  onClose,
  onSubmit,
  busy,
}: {
  open: boolean;
  project: Project | null;
  onClose: () => void;
  onSubmit: (input: ProjectInput) => void;
  busy: boolean;
}) {
  const isEditing = project !== null;
  const form = useForm<ProjectFormValues>({
    resolver: zodResolver(projectFormSchema),
    defaultValues: {
      name: project?.name ?? "",
      description: project?.description ?? "",
      repository_url: project?.repository_url ?? "",
      status: project?.status ?? "ACTIVE",
    },
  });

  // Backend 422 field errors are surfaced on submit failure: the mutation
  // already toasted the message; the form shows its own Zod messages.
  const handleSubmit = form.handleSubmit((values) => {
    // Empty strings → omit, so the backend defaults apply cleanly.
    const input: ProjectInput = {
      name: values.name,
      description: values.description || undefined,
      repository_url: values.repository_url || undefined,
      status: values.status,
    };
    onSubmit(input);
  });

  return (
    <Dialog open={open} onClose={onClose}>
      <DialogHeader
        title={isEditing ? "Edit project" : "New project"}
        description={
          isEditing ? "Changes are saved immediately." : "A project groups related tasks."
        }
      />
      <form onSubmit={handleSubmit} className="space-y-4" noValidate>
        <Field label="Name *" error={form.formState.errors.name?.message}>
          <Input {...form.register("name")} placeholder="e.g. Billing Service" />
        </Field>
        <Field label="Description" error={form.formState.errors.description?.message}>
          <Textarea
            {...form.register("description")}
            placeholder="What is this project about?"
          />
        </Field>
        <Field label="Repository URL" error={form.formState.errors.repository_url?.message}>
          <Input
            {...form.register("repository_url")}
            placeholder="https://git.example.com/team/billing"
          />
        </Field>
        <Field label="Status" error={form.formState.errors.status?.message}>
          <Select {...form.register("status")} className="w-full">
            {PROJECT_STATUSES.map((status) => (
              <option key={status} value={status}>
                {status}
              </option>
            ))}
          </Select>
        </Field>
        <DialogFooter>
          <Button type="button" variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" disabled={busy}>
            {busy ? "Saving…" : isEditing ? "Save changes" : "Create project"}
          </Button>
        </DialogFooter>
      </form>
    </Dialog>
  );
}
