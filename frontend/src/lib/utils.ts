import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/**
 * `cn` — the standard shadcn/ui class-combining helper:
 * - `clsx` turns any mix of strings/objects/arrays into one class string
 *   (falsy values are dropped).
 * - `twMerge` resolves conflicts so later, more specific classes win
 *   (`cn("px-4", "px-2")` → "px-2", not both).
 * Used by every UI component so callers can override defaults safely.
 */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
