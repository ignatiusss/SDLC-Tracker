/**
 * Status + priority badges and the task progress bar (UI-008).
 * Colors are fixed per meaning (status/priority), but they use
 * semi-transparent backgrounds so they read on both themes.
 */
import { Badge } from "@/components/ui/badge";
import type { Priority, TaskStatus } from "@/types/api";

/** Map task status → a stable color (docs/UI_UX_SPECIFICATION.md). */
const STATUS_STYLES: Record<TaskStatus, string> = {
  TODO: "bg-slate-500/15 text-slate-500 dark:text-slate-300 border-transparent",
  IN_PROGRESS: "bg-blue-500/15 text-blue-500 dark:text-blue-300 border-transparent",
  IN_REVIEW: "bg-amber-500/15 text-amber-600 dark:text-amber-300 border-transparent",
  BLOCKED: "bg-orange-500/15 text-orange-600 dark:text-orange-300 border-transparent",
  COMPLETED: "bg-emerald-500/15 text-emerald-600 dark:text-emerald-300 border-transparent",
  CANCELLED: "bg-zinc-500/15 text-zinc-500 dark:text-zinc-400 border-transparent",
};

/** Display label: "IN_PROGRESS" → "In progress". */
export function statusLabel(status: TaskStatus): string {
  return status.replace(/_/g, " ").toLowerCase();
}

export function StatusBadge({ status }: { status: TaskStatus }) {
  return (
    <Badge variant="outline" className={STATUS_STYLES[status] ?? STATUS_STYLES.TODO}>
      {statusLabel(status)}
    </Badge>
  );
}

const PRIORITY_STYLES: Record<Priority, string> = {
  LOW: "bg-zinc-500/15 text-zinc-500 dark:text-zinc-400 border-transparent",
  MEDIUM: "bg-sky-500/15 text-sky-600 dark:text-sky-300 border-transparent",
  HIGH: "bg-amber-500/15 text-amber-600 dark:text-amber-300 border-transparent",
  CRITICAL: "bg-red-500/15 text-red-600 dark:text-red-300 border-transparent",
};

export function PriorityBadge({ priority }: { priority: Priority }) {
  return (
    <Badge variant="outline" className={PRIORITY_STYLES[priority] ?? PRIORITY_STYLES.LOW}>
      {priority.toLowerCase()}
    </Badge>
  );
}

/** Simple determinate progress bar (0–100) for task rows / detail. */
export function ProgressIndicator({ value, className }: { value: number; className?: string }) {
  return (
    <div className={className}>
      <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
        <div
          className="h-full rounded-full bg-primary transition-all"
          style={{ width: `${Math.min(100, Math.max(0, value))}%` }}
        />
      </div>
      <p className="mt-1 text-right text-xs tabular-nums text-muted-foreground">
        {value}%
      </p>
    </div>
  );
}
