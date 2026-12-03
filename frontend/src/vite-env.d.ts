/// <reference types="vite/client" />

/**
 * Environment variables injected by Vite at build time.
 * Declaring them here makes `import.meta.env.VITE_API_BASE` typed instead
 * of `any` — the IDE knows it is a `string | undefined`.
 */
interface ImportMetaEnv {
  /** Base URL of the Rust backend, e.g. "http://127.0.0.1:3000". */
  readonly VITE_API_BASE?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
