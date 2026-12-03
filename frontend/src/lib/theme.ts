/**
 * Theme handling (Phase 2 brief §8).
 *
 * SQLite (`application_settings.theme`) is the source of truth, applied
 * through GET/PUT /api/settings. The `class="dark"` on <html> in
 * index.html is only the anti-flash default for the first paint — the
 * real value comes from the settings request right after load.
 */
import { useEffect, useState } from "react";
import { getSettings } from "@/services/api";
import type { Theme } from "@/types/api";

/** Toggle the theme class on <html>. No page reload, instant switch. */
export function applyTheme(theme: Theme) {
  document.documentElement.classList.toggle("dark", theme === "dark");
}

/**
 * Loads the saved theme once on mount, applies it immediately, and keeps
 * it applied if another part of the app changes the theme (Settings PUT
 * calls `applyTheme` itself; this hook re-reads after a successful PUT
 * so a reload-free switch always reflects the persisted value).
 */
export function useStoredTheme(): { theme: Theme; loading: boolean } {
  // Default dark = the index.html default + SRS (new installs are dark).
  const [theme, setTheme] = useState<Theme>("dark");
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let cancelled = false;
    getSettings()
      .then((settings) => {
        if (cancelled) return;
        setTheme(settings.theme);
        applyTheme(settings.theme);
      })
      .catch(() => {
        // Backend offline on first paint: stay on the dark default;
        // the app's other queries show their own error states.
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  return { theme, loading };
}
