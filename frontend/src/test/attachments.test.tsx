/**
 * Attachment UI tests (Phase 3 brief §8 item 6): list + empty state +
 * upload action + delete confirmation, with the API mocked.
 */
import { describe, it, expect, vi, beforeEach } from "vitest";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { renderWithProviders } from "./test-utils";

vi.mock("@/services/api", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@/services/api")>();
  return {
    ...actual,
    listAttachments: vi.fn(),
    uploadAttachment: vi.fn(),
    deleteAttachment: vi.fn(),
    downloadAttachmentUrl: vi.fn(),
  };
});
import * as api from "@/services/api";

const sampleAttachment = {
  id: 3,
  task_id: 1,
  filename_original: "login-bug.png",
  storage_key: "1/9f2c1ab7d3c4e5f6a7b8c9d0e1f2a3b4.png",
  size_bytes: 204881,
  content_type: "image/png",
  uploaded_at: "2026-12-01T08:00:00Z",
};

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(api.listAttachments).mockResolvedValue([sampleAttachment]);
});

describe("Attachments section", () => {
  it("lists attachments with type, size and date", async () => {
    const { AttachmentsSection } = await import("@/components/shared/attachments-section");
    renderWithProviders(<AttachmentsSection taskId={1} />);
    expect(await screen.findByText("login-bug.png")).toBeInTheDocument();
    // The meta line renders as one paragraph: "PNG image · 200.1 KB · <date>".
    const meta = screen.getByText((text) =>
      text.includes("PNG image") && /200\.\d KB|0\.2 MB/i.test(text),
    );
    expect(meta).toBeInTheDocument();
  });

  it("shows the empty state when the task has no attachments", async () => {
    vi.mocked(api.listAttachments).mockResolvedValue([]);
    const { AttachmentsSection } = await import("@/components/shared/attachments-section");
    renderWithProviders(<AttachmentsSection taskId={1} />);
    expect(await screen.findByText(/no attachments yet/i)).toBeInTheDocument();
  });

  it("uploads through the file picker and toasts the result", async () => {
    vi.mocked(api.uploadAttachment).mockResolvedValue(sampleAttachment);
    const { AttachmentsSection } = await import("@/components/shared/attachments-section");
    renderWithProviders(<AttachmentsSection taskId={1} />);

    const user = userEvent.setup();
    const input = document.querySelector('input[type="file"]') as HTMLInputElement;
    expect(input).not.toBeNull();

    const file = new File(["screenshot bytes"], "screenshot.png", { type: "image/png" });
    // user-event sets input.files itself and fires the change event.
    await user.upload(input, file);

    await waitFor(() =>
      expect(api.uploadAttachment).toHaveBeenCalledWith(1, file),
    );
    expect(await screen.findByText(/screenshot\.png/i)).toBeInTheDocument();
  });

  it("asks for confirmation before deleting", async () => {
    vi.mocked(api.deleteAttachment).mockResolvedValue(undefined as never);
    const { AttachmentsSection } = await import("@/components/shared/attachments-section");
    renderWithProviders(<AttachmentsSection taskId={1} />);

    await screen.findAllByText("login-bug.png");
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: /delete login-bug\.png/i }));

    // The confirm dialog appears; cancelling keeps the row.
    expect(await screen.findByText(/delete "login-bug\.png"?/i)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByText("login-bug.png")).toBeInTheDocument();
    expect(api.deleteAttachment).not.toHaveBeenCalled();
  });
});
