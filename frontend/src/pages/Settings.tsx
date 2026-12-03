/**
 * Settings page — Appearance (theme) + storage diagnostics.
 *
 * The theme switch is the Phase 2 feature (brief §8): Dark / Light
 * options with Sun/Moon icons, applied instantly (no reload), and
 * persisted in SQLite through `PUT /api/settings` — so it survives
 * browser refreshes AND backend restarts. `GET /api/settings` is the
 * read side; the stored value is the source of truth (localStorage is
 * NOT used).
 */
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Moon, Palette, Sun } from "lucide-react";

import { getConfig, getSettings, updateSettings } from "@/services/api";
import { applyTheme } from "@/lib/theme";
import type { Theme } from "@/types/api";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { useToast } from "@/components/ui/toast";

const THEME_OPTIONS: Array<{ value: Theme; label: string; icon: typeof Sun; hint: string }> = [
  { value: "light", label: "Light mode", icon: Sun, hint: "Bright backgrounds, dark text." },
  { value: "dark", label: "Dark mode", icon: Moon, hint: "The default for this app." },
];

export function SettingsPage() {
  const queryClient = useQueryClient();
  const { push } = useToast();

  const settingsQuery = useQuery({
    queryKey: ["settings"],
    queryFn: ({ signal }) => getSettings(signal),
  });
  const config = useQuery({
    queryKey: ["config"],
    queryFn: ({ signal }) => getConfig(signal),
  });

  const currentTheme: Theme = settingsQuery.data?.theme ?? "dark";

  /**
   * Pick a theme: apply it to the DOM immediately (instant, no reload),
   * persist to SQLite, and keep the cached copy fresh for other readers.
   */
  const pickTheme = async (theme: Theme) => {
    if (theme === currentTheme || settingsQuery.isPending) return;
    applyTheme(theme); // instant switch (brief §8 behavior 1–2)
    try {
      const saved = await updateSettings({ theme });
      // Cache the authoritative value; re-apply it so the UI always
      // reflects what SQLite holds.
      queryClient.setQueryData(["settings"], saved);
      applyTheme(saved.theme);
      push("success", `${theme === "dark" ? "Dark" : "Light"} mode is now your default.`);
    } catch (error) {
      // Persisting failed — roll the switch back to the stored value.
      if (settingsQuery.data) applyTheme(settingsQuery.data.theme);
      if (error instanceof Error) push("error", error.message);
    }
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-semibold">Settings</h2>
        <p className="text-sm text-muted-foreground">
          Preferences are stored in your local database and survive restarts.
        </p>
      </div>

      {/* Appearance — the Phase 2 theme switch. */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Palette className="h-4 w-4" /> Appearance
          </CardTitle>
          <CardDescription>
            Theme is saved with GET/PUT /api/settings (application_settings
            table). New installations default to dark mode.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {settingsQuery.isPending ? (
            <p className="text-sm text-muted-foreground">Loading theme preference…</p>
          ) : settingsQuery.isError ? (
            <p className="text-sm text-destructive">
              Could not load settings{" "}
              {settingsQuery.error instanceof Error ? `— ${settingsQuery.error.message}` : "."}
            </p>
          ) : (
            <div
              role="radiogroup"
              aria-label="Theme"
              className="grid gap-3 sm:grid-cols-2"
            >
              {THEME_OPTIONS.map(({ value, label, icon: Icon, hint }) => {
                const selected = currentTheme === value;
                return (
                  <button
                    key={value}
                    type="button"
                    role="radio"
                    aria-checked={selected}
                    onClick={() => pickTheme(value)}
                    className={
                      selected
                        ? "relative rounded-lg border-2 border-primary bg-card p-4 text-left"
                        : "relative rounded-lg border border-input bg-card p-4 text-left hover:bg-accent/40"
                    }
                  >
                    {selected ? (
                      <Check className="absolute right-3 top-3 h-4 w-4 text-primary" />
                    ) : null}
                    <Icon className="h-5 w-5 text-muted-foreground" />
                    <p className="mt-2 text-sm font-medium">{label}</p>
                    <p className="mt-0.5 text-xs text-muted-foreground">{hint}</p>
                  </button>
                );
              })}
            </div>
          )}
        </CardContent>
      </Card>

      {/* Storage diagnostics (from Phase 1, unchanged). */}
      <Card>
        <CardHeader>
          <CardTitle>Storage information</CardTitle>
          <CardDescription>GET /api/config · read-only diagnostics</CardDescription>
        </CardHeader>
        <CardContent>
          {config.status === "pending" ? (
            <p className="text-sm text-muted-foreground">Loading…</p>
          ) : config.status === "error" ? (
            <p className="text-sm text-destructive">
              {config.error instanceof Error ? config.error.message : "failed to load config"}
            </p>
          ) : (
            // status === 'success' here: `config.data` is defined
            <dl className="grid grid-cols-1 gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
              <SettingRow label="App version" value={config.data.app_version} />
              <SettingRow label="Bind address" value={config.data.bind} />
              <SettingRow label="Data directory" value={config.data.data_dir} />
              <SettingRow label="Database" value={config.data.db_path} />
              <SettingRow label="Attachments" value={config.data.attachment_dir} />
              <SettingRow
                label="Upload limits"
                value={`${config.data.limits.max_upload_mb} MB / ${config.data.limits.max_attachments_per_task} files per task`}
              />
            </dl>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

function SettingRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-baseline justify-between gap-4 border-b border-border/50 py-1.5 last:border-0">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="text-right font-mono text-xs">{value}</dd>
    </div>
  );
}
