/**
 * Toast — minimal success/error notifications (Phase 2 brief: create /
 * edit / delete show a toast). A tiny context, no dependency: toasts
 * stack bottom-right and auto-dismiss after 3.5 s.
 */
import * as React from "react";
import { CheckCircle2, XCircle } from "lucide-react";
import { cn } from "@/lib/utils";

interface ToastItem {
  id: number;
  kind: "success" | "error";
  message: string;
}

const ToastContext = React.createContext<{
  push: (kind: "success" | "error", message: string) => void;
} | null>(null);

let nextId = 1;

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [toasts, setToasts] = React.useState<ToastItem[]>([]);

  const push = React.useCallback((kind: "success" | "error", message: string) => {
    const id = nextId++;
    setToasts((current) => [...current, { id, kind, message }]);
    // Auto-dismiss: each toast removes itself after 3.5 s.
    setTimeout(() => {
      setToasts((current) => current.filter((toast) => toast.id !== id));
    }, 3500);
  }, []);

  const api = React.useMemo(() => ({ push }), [push]);

  return (
    <ToastContext.Provider value={api}>
      {children}
      {/* Stack, bottom-right. Theme-aware colors via tokens. */}
      <div className="fixed bottom-4 right-4 z-[60] flex w-80 flex-col gap-2">
        {toasts.map((toast) => (
          <div
            key={toast.id}
            role="status"
            className={cn(
              "flex items-start gap-2 rounded-md border bg-card p-3 text-sm shadow-lg",
              toast.kind === "success"
                ? "border-emerald-500/40 text-emerald-400 dark:text-emerald-300"
                : "border-destructive/50 text-destructive",
            )}
          >
            {toast.kind === "success" ? (
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
            ) : (
              <XCircle className="mt-0.5 h-4 w-4 shrink-0" />
            )}
            <span className="text-foreground">{toast.message}</span>
          </div>
        ))}
      </div>
    </ToastContext.Provider>
  );
}

/** `useToast().push("success", "Project created")` */
export function useToast() {
  const context = React.useContext(ToastContext);
  if (!context) throw new Error("useToast must be used inside <ToastProvider>");
  return context;
}
