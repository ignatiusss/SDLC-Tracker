/**
 * WorkLogSection — the per-task work log history + add/edit/delete
 * (Phase 3 brief §5, SRS FR-005/FR-006, API-013…016).
 *
 * Rendered inside the Task Detail page. All data comes from the backend
 * (totals are computed in SQL, FR-006); mutations invalidate the task
 * caches + dashboard so the durations everywhere refresh.
 */
import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { Clock4, Pencil, Plus, Trash2 } from "lucide-react";

import {
  createWorkLog,
  deleteWorkLog,
  listWorkLogs,
  updateWorkLog,
} from "@/services/api";
import type { WorkLog } from "@/types/api";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogFooter,
  DialogHeader,
} from "@/components/ui/dialog";
import { Field, Input, Textarea } from "@/components/ui/field";
import { useToast } from "@/components/ui/toast";
import { ConfirmDialog } from "@/components/shared/confirm-dialog";
import { EmptyState } from "@/components/shared/page-states";

/** "90" → "1h 30m", "45" → "45m" (SRS FR-006 Hh Mm rendering). */
export function formatDuration(totalMinutes: number): string {
  if (totalMinutes < 60) return `${totalMinutes}m`;
  const hours = Math.floor(totalMinutes / 60);
  const minutes = totalMinutes % 60;
  return minutes === 0 ? `${hours}h` : `${hours}h ${minutes}m`;
}

const logFormSchema = z.object({
  activity_date: z.string().regex(/^\d{4}-\d{2}-\d{2}$/, "Format: YYYY-MM-DD."),
  description: z.string().max(2000, "Must be at most 2000 characters."),
  // SRS FR-005: 1–1440 minutes (a full day max per log).
  duration_minutes: z.number({ invalid_type_error: "Enter a number." }).int("Whole minutes only.").min(1, "Must be at least 1.").max(1440, "Maximum is 1440 (24 h)."),
});
type LogFormValues = z.infer<typeof logFormSchema>;

type LogFormMode =
  | { open: false }
  | { open: true; log: WorkLog } // edit
  | { open: true; log: null }; // create

export function WorkLogSection({ taskId }: { taskId: number }) {
  const queryClient = useQueryClient();
  const { push } = useToast();
  const [form, setForm] = useState<LogFormMode>({ open: false });
  const [deleting, setDeleting] = useState<WorkLog | null>(null);

  const logsQuery = useQuery({
    queryKey: ["tasks", "logs", taskId],
    queryFn: ({ signal }) => listWorkLogs(taskId, { order: "asc" }, signal),
  });

  /** After any log mutation: the task's total_minutes + the dashboard. */
  const invalidateLogData = () => {
    queryClient.invalidateQueries({ queryKey: ["tasks", "logs", taskId] });
    queryClient.invalidateQueries({ queryKey: ["tasks"] });
    queryClient.invalidateQueries({ queryKey: ["tasks", "detail", taskId] });
    queryClient.invalidateQueries({ queryKey: ["dashboard"] });
  };

  const createMutation = useMutation({
    mutationFn: (input: { activity_date: string; description?: string; duration_minutes: number }) =>
      createWorkLog(taskId, input),
    onSuccess: () => {
      push("success", "Work log added.");
      setForm({ open: false });
      invalidateLogData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
    },
  });

  const updateMutation = useMutation({
    mutationFn: ({ log, input }: { log: WorkLog; input: { activity_date: string; description?: string; duration_minutes: number } }) =>
      updateWorkLog(log.id, input),
    onSuccess: () => {
      push("success", "Work log updated.");
      setForm({ open: false });
      invalidateLogData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (logId: number) => deleteWorkLog(logId),
    onSuccess: () => {
      push("success", "Work log deleted.");
      setDeleting(null);
      invalidateLogData();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      setDeleting(null);
    },
  });

  const logs = logsQuery.data?.items ?? [];
  const totalMinutes = logs.reduce((sum, log) => sum + log.duration_minutes, 0);

  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Clock4 className="h-4 w-4 text-muted-foreground" />
          <h2 className="text-base font-semibold">Work log</h2>
        </div>
        <Button size="sm" onClick={() => setForm({ open: true, log: null })}>
          <Plus className="h-4 w-4" /> Add log
        </Button>
      </div>

      {logsQuery.isLoading ? (
        <p className="py-4 text-center text-sm text-muted-foreground">Loading work logs…</p>
      ) : logsQuery.isError ? (
        <p className="py-4 text-center text-sm text-destructive">
          Could not load work logs{" "}
          {logsQuery.error instanceof Error ? `— ${logsQuery.error.message}` : "."}
        </p>
      ) : logs.length === 0 ? (
        <EmptyState
          title="No work logs yet."
          hint="Record what you did on this task — dates, what it took, and how long."
        />
      ) : (
        <>
          <ul className="divide-y">
            {logs.map((log) => (
              <li key={log.id} className="flex items-center gap-3 py-2.5">
                <div className="w-20 shrink-0 text-xs tabular-nums text-muted-foreground">
                  {log.activity_date}
                </div>
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm">{log.description || "(no description)"}</p>
                </div>
                <span className="text-xs tabular-nums text-muted-foreground">
                  {formatDuration(log.duration_minutes)}
                </span>
                <div className="flex gap-1">
                  <Button
                    variant="ghost"
                    size="icon"
                    onClick={() => setForm({ open: true, log })}
                    aria-label="Edit work log"
                  >
                    <Pencil className="h-4 w-4" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                    onClick={() => setDeleting(log)}
                    aria-label="Delete work log"
                  >
                    <Trash2 className="h-4 w-4" />
                  </Button>
                </div>
              </li>
            ))}
          </ul>
          <p className="text-right text-xs text-muted-foreground">
            Total recorded: <span className="font-medium text-foreground">{formatDuration(totalMinutes)}</span>
          </p>
        </>
      )}

      <LogFormDialog
        mode={form}
        onClose={() => setForm({ open: false })}
        onCreate={(input) => createMutation.mutate(input)}
        onUpdate={(input) => {
          // `form.open` discriminates the union; only the open members carry `log`.
          if (form.open && form.log) updateMutation.mutate({ log: form.log, input });
        }}
        busy={createMutation.isPending || updateMutation.isPending}
      />

      <ConfirmDialog
        open={deleting !== null}
        title="Delete this work log?"
        body={
          deleting
            ? `"${deleting.description || "(no description)"}" from ${deleting.activity_date} (${formatDuration(deleting.duration_minutes)}) will be removed permanently.`
            : ""
        }
        busy={deleteMutation.isPending}
        onConfirm={() => {
          if (deleting) deleteMutation.mutate(deleting.id);
        }}
        onCancel={() => setDeleting(null)}
      />
    </section>
  );
}

// ---------------------------------------------------------------------------
// Add / edit form (React Hook Form + Zod)
// ---------------------------------------------------------------------------
function LogFormDialog({
  mode,
  onClose,
  onCreate,
  onUpdate,
  busy,
}: {
  mode: LogFormMode;
  onClose: () => void;
  onCreate: (input: { activity_date: string; description?: string; duration_minutes: number }) => void;
  onUpdate: (input: { activity_date: string; description?: string; duration_minutes: number }) => void;
  busy: boolean;
}) {
  const isEditing = mode.open && mode.log !== null;
  // Narrowing helper: with `mode.open` true, the union member carries `log`.
  const log = mode.open ? mode.log : null;

  const form = useForm<LogFormValues>({
    resolver: zodResolver(logFormSchema),
    defaultValues: {
      activity_date: log?.activity_date ?? new Date().toISOString().slice(0, 10),
      description: log?.description ?? "",
      duration_minutes: log?.duration_minutes ?? 60,
    },
  });

  const handleSubmit = form.handleSubmit((values) => {
    const input = {
      activity_date: values.activity_date,
      description: values.description || undefined,
      duration_minutes: values.duration_minutes,
    };
    if (isEditing) onUpdate(input);
    else onCreate(input);
  });

  return (
    <Dialog open={mode.open} onClose={onClose}>
      <DialogHeader
        title={isEditing ? "Edit work log" : "Add work log"}
        description={
          isEditing
            ? "The log stays on this task (the association is immutable)."
            : "Log the work you did — same-day entries are allowed."
        }
      />
      <form onSubmit={handleSubmit} className="space-y-4" noValidate>
        <div className="grid grid-cols-2 gap-4">
          <Field label="Date *" error={form.formState.errors.activity_date?.message}>
            <Input type="date" {...form.register("activity_date")} />
          </Field>
          <Field label="Duration (minutes) *" error={form.formState.errors.duration_minutes?.message}>
            <Input
              type="number"
              min={1}
              max={1440}
              {...form.register("duration_minutes", { valueAsNumber: true })}
            />
          </Field>
        </div>
        <Field label="Description" error={form.formState.errors.description?.message}>
          <Textarea
            {...form.register("description")}
            placeholder="What did you work on?"
          />
        </Field>
        <DialogFooter>
          <Button type="button" variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" disabled={busy}>
            {busy ? "Saving…" : isEditing ? "Save changes" : "Add log"}
          </Button>
        </DialogFooter>
      </form>
    </Dialog>
  );
}
