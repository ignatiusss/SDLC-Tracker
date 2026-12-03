/**
 * Shared page states: loading spinner, empty state, and error state
 * with a Retry button (the three states every list page must show —
 * Phase 2 brief §5/§6).
 */
import { Loader2, SearchX } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { ApiError } from "@/services/api";

export function LoadingState({ label = "Loading…" }: { label?: string }) {
  return (
    <Card>
      <CardContent className="flex flex-col items-center gap-3 py-12">
        <Loader2 className="h-5 w-5 animate-spin text-muted-foreground" />
        <p className="text-sm text-muted-foreground">{label}</p>
      </CardContent>
    </Card>
  );
}

export function EmptyState({
  title,
  hint,
  action,
}: {
  title: string;
  hint?: string;
  action?: React.ReactNode;
}) {
  return (
    <Card>
      <CardContent className="flex flex-col items-center gap-2 py-12">
        <SearchX className="h-8 w-8 text-muted-foreground/60" />
        <p className="text-sm font-medium">{title}</p>
        {hint ? <p className="text-xs text-muted-foreground">{hint}</p> : null}
        {action ? <div className="mt-2">{action}</div> : null}
      </CardContent>
    </Card>
  );
}

/**
 * Error state. Pass the caught error: if it is an `ApiError` with
 * 422 field details, they are listed (create/edit forms do the same
 * per field — this is for page-level GET failures).
 */
export function ErrorState({
  error,
  onRetry,
}: {
  error: unknown;
  onRetry: () => void;
}) {
  const apiError = error instanceof ApiError ? error : null;
  return (
    <Card>
      <CardContent className="flex flex-col items-center gap-3 py-12 text-center">
        <p className="text-sm font-medium text-destructive">
          {apiError ? apiError.message : "Something went wrong."}
        </p>
        {apiError && apiError.details.length > 0 ? (
          <ul className="list-inside list-disc text-xs text-muted-foreground">
            {apiError.details.map((detail) => (
              <li key={detail.field}>
                <span className="font-medium">{detail.field}:</span> {detail.reason}
              </li>
            ))}
          </ul>
        ) : null}
        <Button variant="secondary" size="sm" onClick={onRetry}>
          Retry
        </Button>
      </CardContent>
    </Card>
  );
}
