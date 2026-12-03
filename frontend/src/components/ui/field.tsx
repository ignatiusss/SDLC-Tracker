/**
 * Form field primitives: styled Label / Input / Textarea / Select.
 *
 * Plain native elements + Tailwind theme tokens (bg-background,
 * border-input, ...) so they work in light AND dark without extra CSS.
 * React Hook Form connects them via `...register("field")` spread on
 * Input/Textarea and `...register("field")` on Select.
 */
import * as React from "react";
import { cn } from "@/lib/utils";

/** Shared look for every control: theme-aware border + background. */
const controlClasses =
  "w-full rounded-md border border-input bg-background px-3 py-2 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-50";

const Label = ({ className, ...props }: React.LabelHTMLAttributes<HTMLLabelElement>) => (
  <label className={cn("mb-1 block text-sm font-medium", className)} {...props} />
);

/**
 * Field — one labelled control with an error line. The control lives
 * INSIDE the <label>, so the association is implicit (accessible +
 * testable via getByLabelText). `error` shows the per-field message from
 * Zod / the backend 422 envelope.
 */
export function Field({
  label,
  error,
  children,
  className,
}: {
  label: string;
  error?: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={cn("space-y-1", className)}>
      <label className="block text-sm font-medium">
        <span className="mb-1 block">{label}</span>
        {children}
      </label>
      {error ? <p className="text-xs text-destructive">{error}</p> : null}
    </div>
  );
}

const Input = React.forwardRef<HTMLInputElement, React.InputHTMLAttributes<HTMLInputElement>>(
  ({ className, ...props }, ref) => (
    <input ref={ref} className={cn(controlClasses, className)} {...props} />
  ),
);
Input.displayName = "Input";

const Textarea = React.forwardRef<HTMLTextAreaElement, React.TextareaHTMLAttributes<HTMLTextAreaElement>>(
  ({ className, ...props }, ref) => (
    <textarea ref={ref} rows={3} className={cn(controlClasses, "resize-y", className)} {...props} />
  ),
);
Textarea.displayName = "Textarea";

const Select = React.forwardRef<HTMLSelectElement, React.SelectHTMLAttributes<HTMLSelectElement>>(
  ({ className, children, ...props }, ref) => (
    <select ref={ref} className={cn(controlClasses, "appearance-none", className)} {...props}>
      {children}
    </select>
  ),
);
Select.displayName = "Select";

export { Label, Input, Textarea, Select, controlClasses };
