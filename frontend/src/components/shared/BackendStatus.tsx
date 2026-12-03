/**
 * BackendStatus — the dashboard's connection indicator (Phase 1 STEP 4).
 *
 * Uses TanStack Query to poll `GET /api/health`:
 * - loading  → "Checking backend…"
 * - error    → red badge + Retry button (refetch = explicit user action)
 * - success  → green badge with the backend's message
 *
 * The query key ['health'] is also what later mutations will invalidate
 * when they need a fresh dashboard (docs/FRONTEND_ARCHITECTURE.md §3).
 *
 * Note the `status` checks: TanStack Query v5 types are a discriminated
 * union on `.status`, so `status === 'success'` is the only way the
 * compiler can prove `data` is defined (a `.isSuccess` property check does
 * not narrow the type).
 */
import { useQuery } from "@tanstack/react-query";
import { RefreshCw } from "lucide-react";

import { getHealth } from "@/services/api";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";

export function BackendStatus() {
  const health = useQuery({
    queryKey: ["health"],
    queryFn: ({ signal }) => getHealth(signal),
    // Poll every 15 s so the indicator updates if the backend restarts.
    refetchInterval: 15_000,
  });

  return (
    <Card>
      <CardHeader>
        <CardTitle>Backend connection</CardTitle>
        <CardDescription>
          GET /api/health · Rust + Axum · http://127.0.0.1:3000
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-3">
        {health.status === "pending" ? (
          <p className="text-sm text-muted-foreground">Checking backend…</p>
        ) : health.status === "error" ? (
          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <Badge variant="error">Disconnected</Badge>
              <span className="text-sm text-muted-foreground">
                {health.error instanceof Error ? health.error.message : "unknown error"}
              </span>
            </div>
            <Button size="sm" variant="secondary" onClick={() => health.refetch()}>
              <RefreshCw className="h-4 w-4" />
              Retry
            </Button>
          </div>
        ) : (
          <div className="space-y-2">
            {/* status === 'success' here, so `health.data` is defined */}
            <div className="flex items-center gap-2">
              <Badge variant="success">Connected</Badge>
              <span className="text-sm text-muted-foreground">{health.data.message}</span>
            </div>
            <p className="text-xs text-muted-foreground">
              Last checked {new Date(health.dataUpdatedAt).toLocaleTimeString()}
            </p>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
