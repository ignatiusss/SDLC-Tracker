import { fileURLToPath } from "node:url";
import path from "node:path";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Vite config for the Personal SDLC Tracker frontend.
// - dev server on :5173 (docs/SRS.md NFR-011, Phase 1 brief STEP 5)
// - the backend is reached over HTTP with CORS (127.0.0.1:3000), so no
//   dev-server proxy is needed; the API base lives in VITE_API_BASE.
//
// The "@" alias mirrors `paths` in tsconfig.json: TypeScript uses the
// tsconfig mapping, Rollup (Vite bundling) needs its own — both must
// agree or the production build fails to resolve "@/..." imports.
const rootDir = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@": path.resolve(rootDir, "src"),
    },
  },
  server: {
    port: 5173,
  },
  preview: {
    port: 4173,
  },
});
