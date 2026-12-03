/**
 * Reports page tests (Phase 4 brief §9): rendering, date range
 * validation, preview states, and the three export actions with a
 * mocked API (no network, no running backend).
 */
import { describe, it, expect, vi, beforeEach } from "vitest";
import { fireEvent, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { renderWithProviders } from "./test-utils";

vi.mock("@/services/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/services/api")>();
  return {
    ...actual,
    getReportSummary: vi.fn(),
    downloadReport: vi.fn(),
    saveBlob: vi.fn(),
  };
});
import * as api from "@/services/api";
import type { ReportData } from "@/types/api";
import { ReportsPage } from "@/pages/Reports";

function sampleReport(overrides: Partial<ReportData> = {}): ReportData {
  return {
    from: "2026-12-01",
    to: "2026-12-03",
    used_defaults: false,
    generated_at: "2026-12-03T06:00:00Z",
    total_tasks: 1,
    total_minutes: 90,
    total_logs: 1,
    projects: [
      {
        name: "Payments Gateway",
        description: "Billing pipeline",
        minutes: 90,
        tasks: [
          {
            task_number: "T-0001",
            title: "Retry queue",
            category: "FEATURE",
            priority: "HIGH",
            status: "IN_PROGRESS",
            progress: 45,
            git_branch: "fix/retry",
            commit_hash: "abc123",
            doc_url: "",
            target_end_date: "",
            result_summary: "",
            notes_blockers: "",
            total_minutes: 90,
            logs: [
              {
                activity_date: "2026-12-02",
                description: "Wired the retry queue",
                duration_minutes: 90,
                task_number: "T-0001",
              },
            ],
          },
        ],
      },
    ],
    ...overrides,
  };
}

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.getReportSummary).mockResolvedValue(sampleReport());
  vi.mocked(api.downloadReport).mockResolvedValue({
    blob: new Blob(["x"], { type: "application/pdf" }),
    filename: "sdlc-report_2026-12-01_2026-12-03.pdf",
  });
  vi.mocked(api.saveBlob).mockImplementation(() => undefined);
});

describe("ReportsPage", () => {
  it("renders the presets, rules note and preview summary", async () => {
    renderWithProviders(<ReportsPage />);
    for (const label of ["Daily", "Weekly", "Monthly", "Custom"]) {
      expect(screen.getByRole("button", { name: new RegExp(label, "i") })).toBeInTheDocument();
    }
    expect(await screen.findByText(/Inclusion rule A-06/i)).toBeInTheDocument();
    // The preview shows the authoritative numbers.
    expect(await screen.findByText("In-scope tasks")).toBeInTheDocument();
    expect(screen.getByText("1h 30m")).toBeInTheDocument(); // 90 minutes
    expect(screen.getByText("Payments Gateway")).toBeInTheDocument();
  });

  it("shows a loading state before the preview arrives", () => {
    vi.mocked(api.getReportSummary).mockImplementation(
      () => new Promise(() => undefined),
    );
    renderWithProviders(<ReportsPage />);
    expect(screen.getByText("Loading report summary…")).toBeInTheDocument();
  });

  it("shows the empty state for a period without activity", async () => {
    vi.mocked(api.getReportSummary).mockResolvedValue(
      sampleReport({
        total_tasks: 0,
        total_minutes: 0,
        total_logs: 0,
        projects: [],
      }),
    );
    renderWithProviders(<ReportsPage />);
    expect(await screen.findByText(/No recorded activity/i)).toBeInTheDocument();
  });

  it("shows the error state with Retry when the preview fails", async () => {
    vi.mocked(api.getReportSummary).mockRejectedValue(
      new api.ApiError(500, "EXPORT_FAILED", "backend down", []),
    );
    renderWithProviders(<ReportsPage />);
    expect(await screen.findByText(/backend down/i)).toBeInTheDocument();
    const retry = screen.getByRole("button", { name: /retry/i });
    expect(retry).toBeInTheDocument();
  });

  it("validates the custom date range (from > to)", async () => {
    const user = userEvent.setup();
    renderWithProviders(<ReportsPage />);
    await user.click(screen.getByRole("button", { name: /custom/i }));
    // Date inputs: set the values directly (jsdom date inputs ignore
    // per-character typing); React's onChange fires on value change.
    fireEvent.change(screen.getByLabelText("From"), { target: { value: "2026-12-05" } });
    fireEvent.change(screen.getByLabelText("To"), { target: { value: "2026-12-01" } });
    expect(
      await screen.findByText("From must be on or before To."),
    ).toBeInTheDocument();
    // Exports are disabled while the range is invalid.
    expect(screen.getByRole("button", { name: /export pdf/i })).toBeDisabled();
  });

  it("downloads the PDF and saves it with the Content-Disposition filename", async () => {
    const user = userEvent.setup();
    renderWithProviders(<ReportsPage />);
    await user.click(await screen.findByRole("button", { name: /export pdf/i }));
    await vi.waitFor(() => expect(api.downloadReport).toHaveBeenCalledTimes(1));
    expect(api.downloadReport).toHaveBeenCalledWith(
      "pdf",
      expect.objectContaining({ to: expect.any(String) }),
      expect.any(AbortSignal),
    );
    await waitFor(() =>
      expect(api.saveBlob).toHaveBeenCalledWith(
        expect.any(Blob),
        "sdlc-report_2026-12-01_2026-12-03.pdf",
      ),
    );
    expect(await screen.findByText(/PDF report downloaded/i)).toBeInTheDocument();
  });

  it("downloads Excel and Markdown through the matching endpoints", async () => {
    const user = userEvent.setup();
    renderWithProviders(<ReportsPage />);
    await user.click(screen.getByRole("button", { name: /export excel/i }));
    await user.click(await screen.findByRole("button", { name: /export markdown/i }));
    await vi.waitFor(() =>
      expect(api.downloadReport).toHaveBeenCalledWith(
        "excel",
        expect.objectContaining({ to: expect.any(String) }),
        expect.any(AbortSignal),
      ),
    );
    await vi.waitFor(() =>
      expect(api.downloadReport).toHaveBeenCalledWith(
        "markdown",
        expect.objectContaining({ to: expect.any(String) }),
        expect.any(AbortSignal),
      ),
    );
  });

  it("prevents double-clicks: a second click while exporting does nothing", async () => {
    let release: (value: unknown) => void = () => undefined;
    const gate = new Promise((resolve) => {
      release = resolve;
    });
    vi.mocked(api.downloadReport).mockImplementation(async () => {
      await gate;
      return { blob: new Blob(), filename: "r.pdf" };
    });
    const user = userEvent.setup();
    renderWithProviders(<ReportsPage />);
    const exportPdf = screen.getByRole("button", { name: /export pdf/i });
    void user.click(exportPdf);
    await waitFor(() => expect(api.downloadReport).toHaveBeenCalledTimes(1));
    // Still running: the button is disabled (busy) and re-clicks are no-ops.
    expect(exportPdf).toBeDisabled();
    release({});
    await vi.waitFor(() =>
      expect(api.downloadReport).toHaveBeenCalledTimes(1),
    );
  });

  it("reports a failed export as an error toast", async () => {
    vi.mocked(api.downloadReport).mockRejectedValue(
      new api.ApiError(500, "EXPORT_FAILED", "render failed", []),
    );
    const user = userEvent.setup();
    renderWithProviders(<ReportsPage />);
    await user.click(await screen.findByRole("button", { name: /export pdf/i }));
    expect(await screen.findByText(/render failed/i)).toBeInTheDocument();
  });
});
