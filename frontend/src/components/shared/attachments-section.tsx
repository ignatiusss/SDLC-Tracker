/**
 * AttachmentsSection — task attachments: upload, list, download, delete
 * (Phase 3 brief §6, SRS FR-007, API-017…020).
 *
 * Rendered inside the Task Detail page. Uploads go through a plain file
 * picker (the backend enforces type/size/cap limits; its error messages
 * surface as toasts). File size is shown human-readable.
 */
import { useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, FileText, Paperclip, Trash2, Upload } from "lucide-react";

import {
  deleteAttachment,
  downloadAttachmentUrl,
  listAttachments,
  uploadAttachment,
} from "@/services/api";
import type { Attachment } from "@/types/api";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { ConfirmDialog } from "@/components/shared/confirm-dialog";
import { EmptyState } from "@/components/shared/page-states";

/** "2.4 MB" style formatting for file sizes. */
function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** Short type label from the MIME type ("image/png" → "PNG image"). */
function fileTypeLabel(contentType: string): string {
  const subtype = contentType.split("/")[1] ?? "";
  const labels: Record<string, string> = {
    png: "PNG image",
    jpeg: "JPEG image",
    gif: "GIF image",
    webp: "WebP image",
    pdf: "PDF document",
    markdown: "Markdown",
    plain: "Text",
    csv: "CSV",
    zip: "ZIP archive",
  };
  return labels[subtype] ?? subtype.toUpperCase();
}

export function AttachmentsSection({ taskId }: { taskId: number }) {
  const queryClient = useQueryClient();
  const { push } = useToast();
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [deleting, setDeleting] = useState<Attachment | null>(null);
  const [uploading, setUploading] = useState(false);

  const attachmentsQuery = useQuery({
    queryKey: ["tasks", "attachments", taskId],
    queryFn: ({ signal }) => listAttachments(taskId, signal),
  });

  const invalidateAttachments = () => {
    queryClient.invalidateQueries({ queryKey: ["tasks", "attachments", taskId] });
  };

  const uploadMutation = useMutation({
    mutationFn: (file: File) => uploadAttachment(taskId, file),
    onMutate: () => setUploading(true),
    onSettled: () => setUploading(false),
    onSuccess: (_attachment, file) => {
      push("success", `"${file.name}" uploaded.`);
      invalidateAttachments();
    },
    onError: (error: unknown, file) => {
      // The backend's 413/415/409/422 messages are user-ready.
      if (error instanceof Error) push("error", `Could not upload ${file.name}: ${error.message}`);
      invalidateAttachments();
    },
  });

  const deleteMutation = useMutation({
    mutationFn: (attachmentId: number) => deleteAttachment(attachmentId),
    onSuccess: () => {
      push("success", "Attachment deleted.");
      setDeleting(null);
      invalidateAttachments();
    },
    onError: (error: unknown) => {
      if (error instanceof Error) push("error", error.message);
      setDeleting(null);
    },
  });

  /** Download = fetch the bytes (backend re-sanitizes the filename), open a temp object URL. */
  const download = async (attachment: Attachment) => {
    try {
      const url = await downloadAttachmentUrl(attachment.id);
      const link = document.createElement("a");
      link.href = url;
      link.download = attachment.filename_original;
      document.body.appendChild(link);
      link.click();
      link.remove();
      URL.revokeObjectURL(url);
    } catch (error) {
      if (error instanceof Error) push("error", error.message);
    }
  };

  const attachments = attachmentsQuery.data ?? [];

  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Paperclip className="h-4 w-4 text-muted-foreground" />
          <h2 className="text-base font-semibold">Attachments</h2>
        </div>
        <div>
          {/* The hidden input drives the picker button. */}
          <input
            ref={fileInputRef}
            type="file"
            className="hidden"
            accept=".png,.jpg,.jpeg,.gif,.webp,.pdf,.md,.txt,.csv,.xlsx,.docx,.pptx,.zip"
            onChange={(event) => {
              const file = event.target.files?.[0];
              if (file) uploadMutation.mutate(file);
              event.target.value = ""; // allow re-picking the same file
            }}
          />
          <Button
            size="sm"
            onClick={() => fileInputRef.current?.click()}
            disabled={uploading}
            aria-busy={uploading}
          >
            <Upload className="h-4 w-4" /> {uploading ? "Uploading…" : "Upload file"}
          </Button>
        </div>
      </div>

      {attachmentsQuery.isLoading ? (
        <p className="py-4 text-center text-sm text-muted-foreground">Loading attachments…</p>
      ) : attachmentsQuery.isError ? (
        <p className="py-4 text-center text-sm text-destructive">
          Could not load attachments{" "}
          {attachmentsQuery.error instanceof Error ? `— ${attachmentsQuery.error.message}` : "."}
        </p>
      ) : attachments.length === 0 ? (
        <EmptyState
          title="No attachments yet."
          hint="Upload screenshots or documents (max 25 MB each, 20 files per task)."
        />
      ) : (
        <ul className="divide-y">
          {attachments.map((attachment) => (
            <li key={attachment.id} className="flex items-center gap-3 py-2.5">
              <FileText className="h-4 w-4 shrink-0 text-muted-foreground" />
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium">{attachment.filename_original}</p>
                <p className="text-xs text-muted-foreground">
                  {fileTypeLabel(attachment.content_type)} · {formatBytes(attachment.size_bytes)} ·{" "}
                  {new Date(attachment.uploaded_at).toLocaleDateString()}
                </p>
              </div>
              <div className="flex gap-1">
                <Button
                  variant="ghost"
                  size="icon"
                  onClick={() => download(attachment)}
                  aria-label={`Download ${attachment.filename_original}`}
                >
                  <Download className="h-4 w-4" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                  onClick={() => setDeleting(attachment)}
                  aria-label={`Delete ${attachment.filename_original}`}
                >
                  <Trash2 className="h-4 w-4" />
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}

      <ConfirmDialog
        open={deleting !== null}
        title={`Delete "${deleting?.filename_original}"?`}
        body="The file and its record are removed permanently."
        busy={deleteMutation.isPending}
        onConfirm={() => {
          if (deleting) deleteMutation.mutate(deleting.id);
        }}
        onCancel={() => setDeleting(null)}
      />
    </section>
  );
}
