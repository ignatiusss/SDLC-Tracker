/**
 * Reports page (UI-018/UI-019, Phase 4 brief §8).
 *
 * Presets: Daily / Weekly / Monthly / Custom — the custom preset reveals a
 * date pair. The range is validated client-side for UX (the backend is
 * authoritative and rejects bad ranges with 400). The preview comes from
 * `GET /api/reports/summary` (the same dataset the file exports render),
 * and each export button downloads the file from the matching endpoint.
 * Double-clicks are guarded by a per-format pending flag; the UI-019
 * 30-second timeout is an AbortController.
 */
import { useEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { FileText, FileSpreadsheet, File } from "lucide-react";

import {
  downloadReport,
  getReportSummary,
  saveBlob,
} from "@/services/api";
import type { ReportRangeParams } from "@/services/api";
import type { ReportData } from "@/types/api";
import { Button } from "@/components/ui/button";
import { Field, Input } from "@/components/ui/field";
import { useToast } from "@/components/ui/toast";
import { ErrorState, LoadingState } from "@/components/shared/page-states";
import { formatDuration } from "@/components/shared/work-log-section";

/** UI-019: exports time out after 30 seconds. */
const EXPORT_TIMEOUT_MS = 30_000;

type Preset = "daily" | "weekly" | "monthly" | "custom";

/** ISO week's Monday, local time (the A-09 default, mirrored for UX). */
function mondayOfIsoWeek(date: Date): Date {
  const day = date.getDay(); // 0 = Sunday
  const diff = day === 0 ? 6 : day - 1;
  const monday = new Date(date);
  monday.setDate(date.getDate() - diff);
  return monday;
}

/** The date range each preset points at (Custom keeps user input). */
function presetRange(preset: Preset, customFrom: string, customTo: string): ReportRangeParams {
  const today = new Date();
  const iso = (d: Date) =>
    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  switch (preset) {
    case "daily":
      return { from: iso(today), to: iso(today) };
    case "weekly":
      return { from: iso(mondayOfIsoWeek(today)), to: iso(today) };
    case "monthly": {
      const start = new Date(today.getFullYear(), today.getMonth(), 1);
      return { from: iso(start), to: iso(today) };
    }
    case "custom":
      return { from: customFrom, to: customTo };
  }
}

/** Client-side range check — same rules as the backend (API-022). */
function rangeError(from: string, to: string): string | null {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(from) || !/^\d{4}-\d{2}-\d{2}$/.test(to)) {
    return "Enter both dates as YYYY-MM-DD.";
  }
  if (from > to) return "From must be on or before To.";
  const spanDays =
    (new Date(to).getTime() - new Date(from).getTime()) / 86_400_000;
  if (spanDays > 370) return "The period is longer than 370 days.";
  return null;
}

export function ReportsPage() {
  const { push } = useToast();
  const [preset, setPreset] = useState<Preset>("weekly");
  const [customFrom, setCustomFrom] = useState("");
  const [customTo, setCustomTo] = useState("");
  const [exporting, setExporting] = useState<
    Partial<Record<"markdown" | "excel" | "pdf", boolean>>
  >({});

  const params = useMemo(
    () => presetRange(preset, customFrom, customTo),
    [preset, customFrom, customTo],
  );
  const error = rangeError(params.from ?? "", params.to ?? "");

  // The preview: same dataset the exports render (authoritative totals).
  const previewQuery = useQuery({
    queryKey: ["reports", "summary", params.from, params.to],
    queryFn: ({ signal }) => getReportSummary(params, signal),
    enabled: !error && preset !== "custom",
  });

  // Refresh the preview when the custom dates become valid.
  useEffect(() => {
    if (preset === "custom" && !error) {
      previewQuery.refetch();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [error, preset]);

  const data: ReportData | undefined = previewQuery.data;

  const runExport = (format: "markdown" | "excel" | "pdf", label: string) => async () => {
    if (exporting[format]) return; // double-click guard (brief §8).
    if (error) {
      push("error", error);
      return;
    }
    setExporting((current) => ({ ...current, [format]: true }));
    try {
      const controller = new AbortController();
      const timeout = setTimeout(() => controller.abort(), EXPORT_TIMEOUT_MS);
      const { blob, filename } = await downloadReport(format, params, controller.signal);
      clearTimeout(timeout);
      saveBlob(blob, filename);
      push("success", `${label} downloaded: ${filename}`);
    } catch (err) {
      const message =
        err instanceof Error && err.name === "AbortError"
          ? "Export timed out (30 s)."
          : err instanceof Error
            ? err.message
            : "Export failed.";
      push("error", message);
    } finally {
      setExporting((current) => ({ ...current, [format]: false }));
    }
  };

  const busy = Object.values(exporting).some(Boolean);

  return (
    <div className="space-y-4">
      <div>
        <h2 className="text-lg font-semibold">Reports</h2>
        <p className="text-sm text-muted-foreground">
          Activity reports from your local database — the same data set in
          Markdown, Excel and PDF (SRS FR-010).
        </p>
      </div>

      {/* Presets (UI-018): segmented control + custom date pair. */}
      <div className="flex flex-wrap items-end gap-3">
        <div className="flex rounded-md border">
          {(["daily", "weekly", "monthly", "custom"] as Preset[]).map((value) => (
            <button
              key={value}
              type="button"
              onClick={() => setPreset(value)}
              className={`px-3 py-1.5 text-sm capitalize ${
                preset === value
                  ? "bg-primary text-primary-foreground"
                  : "text-muted-foreground hover:text-foreground"
              }`}
            >
              {value}
            </button>
          ))}
        </div>
        {preset === "custom" && (
          <div className="flex items-end gap-2">
            <Field label="From">
              <Input
                id="report-from"
                type="date"
                value={customFrom}
                onChange={(e) => setCustomFrom(e.target.value)}
                aria-label="Report from date"
              />
            </Field>
            <Field label="To">
              <Input
                id="report-to"
                type="date"
                value={customTo}
                onChange={(e) => setCustomTo(e.target.value)}
                aria-label="Report to date"
              />
            </Field>
          </div>
        )}
      </div>
      {error && preset === "custom" && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      <p className="text-xs text-muted-foreground">
        Inclusion rule A-06: a task is included when it has at least one
        work log in the period, or it is open and was created/updated in the
        period.
      </p>

      {/* Export buttons — disabled while any export runs (brief §8). */}
      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          disabled={busy || !!error}
          onClick={runExport("pdf", "PDF report")}
        >
          <FileText className="h-4 w-4" />
          {exporting.pdf ? "Exporting…" : "Export PDF"}
        </Button>
        <Button
          variant="outline"
          disabled={busy || !!error}
          onClick={runExport("excel", "Excel report")}
        >
          <FileSpreadsheet className="h-4 w-4" />
          {exporting.excel ? "Exporting…" : "Export Excel"}
        </Button>
        <Button
          variant="outline"
          disabled={busy || !!error}
          onClick={runExport("markdown", "Markdown report")}
        >
          <File className="h-4 w-4" />
          {exporting.markdown ? "Exporting…" : "Export Markdown"}
        </Button>
      </div>

      {/* Preview: the authoritative summary of the selected period. */}
      <section className="rounded-md border bg-card p-4">
        <h3 className="mb-3 text-sm font-semibold">Report preview</h3>
        {previewQuery.isError ? (
          <ErrorState
            error={previewQuery.error}
            onRetry={() => previewQuery.refetch()}
          />
        ) : !data ? (
          <LoadingState label="Loading report summary…" />
        ) : data.total_tasks === 0 && data.total_logs === 0 ? (
          <p className="py-6 text-center text-sm text-muted-foreground">
            No recorded activity in this period — the export will be an
            empty report.
          </p>
        ) : (
          <div className="grid gap-4 sm:grid-cols-3">
            <div>
              <p className="text-xs text-muted-foreground">In-scope tasks</p>
              <p className="text-2xl font-semibold tabular-nums">{data.total_tasks}</p>
            </div>
            <div>
              <p className="text-xs text-muted-foreground">Recorded work</p>
              <p className="text-2xl font-semibold tabular-nums">
                {formatDuration(data.total_minutes)}
              </p>
            </div>
            <div>
              <p className="text-xs text-muted-foreground">Work log entries</p>
              <p className="text-2xl font-semibold tabular-nums">{data.total_logs}</p>
            </div>
            {data.projects.length > 0 && (
              <div className="sm:col-span-3">
                <p className="mb-1 text-xs font-medium text-muted-foreground">
                  Minutes by project
                </p>
                <ul className="divide-y text-sm">
                  {data.projects.map((project) => (
                    <li key={project.name} className="flex items-center justify-between py-1.5">
                      <span>{project.name}</span>
                      <span className="tabular-nums text-muted-foreground">
                        {formatDuration(project.minutes)} · {project.tasks.length} task(s)
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <p className="text-xs text-muted-foreground sm:col-span-3">
              Period {data.from} .. {data.to}
              {data.used_defaults ? " (defaults: current week .. today)" : ""}
            </p>
          </div>
        )}
      </section>
    </div>
  );
}
