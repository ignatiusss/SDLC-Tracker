/**
 * Work Log form tests (Phase 3 brief §8 items 5 + 10): Zod validation
 * and the successful create flow with a mocked API response.
 */
import { describe, it, expect, vi, beforeEach } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { renderWithProviders } from "./test-utils";

vi.mock("@/services/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/services/api")>();
  return {
    ...actual,
    listWorkLogs: vi.fn(),
    createWorkLog: vi.fn(),
    updateWorkLog: vi.fn(),
    deleteWorkLog: vi.fn(),
    listProjects: vi.fn(),
  };
});
import * as api from "@/services/api";

const sampleLog: import("@/types/api").WorkLog = {
  id: 7,
  task_id: 1,
  activity_date: "2026-12-02",
  description: "Implemented the retry queue",
  duration_minutes: 90,
  created_at: "2026-12-02T10:00:00Z",
  updated_at: "2026-12-02T10:00:00Z",
};

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.listWorkLogs).mockResolvedValue({
    items: [sampleLog],
    page: 1,
    per_page: 50,
    total: 1,
  });
  vi.mocked(api.listProjects).mockResolvedValue({
    items: [{ id: 1, name: "P", description: "", repository_url: "", status: "ACTIVE", created_at: "", updated_at: "" }],
    page: 1,
    per_page: 50,
    total: 1,
  });
});

describe("Work log form validation", () => {
  it("rejects an invalid duration with a per-field message", async () => {
    const { WorkLogSection } = await import("@/components/shared/work-log-section");
    renderWithProviders(<WorkLogSection taskId={1} />);

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /add log/i }));

    // Set the duration input (the 2nd number input in the form).
    const durationInput = screen.getByLabelText(/duration/i) as HTMLInputElement;
    await user.clear(durationInput);
    await user.type(durationInput, "0");

    const dialog = screen.getByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Add log" }));
    await waitFor(() =>
      expect(screen.getByText(/at least 1/i)).toBeInTheDocument(),
    );
    // The API must NOT be called for an invalid form.
    expect(api.createWorkLog).not.toHaveBeenCalled();
  });

  it("creates a valid log and shows the success toast (mocked 201)", async () => {
    vi.mocked(api.createWorkLog).mockResolvedValue(sampleLog);
    const { WorkLogSection } = await import("@/components/shared/work-log-section");
    renderWithProviders(<WorkLogSection taskId={1} />);

    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /add log/i }));

    const durationInput = screen.getByLabelText(/duration/i) as HTMLInputElement;
    await user.clear(durationInput);
    await user.type(durationInput, "120");

    const dialog = screen.getByRole("dialog");
    await user.click(within(dialog).getByRole("button", { name: "Add log" }));

    await waitFor(() =>
      expect(api.createWorkLog).toHaveBeenCalledWith(
        1,
        expect.objectContaining({ duration_minutes: 120 }),
      ),
    );
    expect(await screen.findByText(/work log added/i)).toBeInTheDocument();
  });

  it("lists existing logs with the total duration", async () => {
    const { WorkLogSection } = await import("@/components/shared/work-log-section");
    renderWithProviders(<WorkLogSection taskId={1} />);
    expect(await screen.findByText("Implemented the retry queue")).toBeInTheDocument();
    // 90 minutes renders as "1h 30m" (row + total line both show it).
    expect((await screen.findAllByText("1h 30m")).length).toBeGreaterThanOrEqual(1);
  });
});
