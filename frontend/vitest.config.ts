/**
 * Vitest config — the Phase 3 frontend test foundation.
 *
 * Mirrors vite.config.ts (same "@ → src" alias + react plugin) so the
 * tests run the real component tree under jsdom. Run with
 * `npm run test` (single pass) or `npm run test -- --watch`.
 */
import { fileURLToPath } from "node:url";
import path from "node:path";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const rootDir = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": path.resolve(rootDir, "src"),
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
    // Each test file gets a fresh DOM; components are lightweight.
    pool: "forks",
  },
});
