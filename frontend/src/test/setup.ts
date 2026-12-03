/**
 * Test setup (vitest `setupFiles`): jest-dom matchers, jsdom polyfills,
 * and DOM cleanup between tests.
 *
 * RTL's auto-cleanup only hooks into a *global* afterEach; this project
 * imports vitest functions explicitly (no `globals: true`), so we register
 * the cleanup here — otherwise renders from earlier tests leak into
 * later ones (duplicate elements).
 */
import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

afterEach(() => {
  cleanup();
});

// jsdom has no createObjectURL (attachments download uses it).
if (typeof URL.createObjectURL === "undefined") {
  URL.createObjectURL = (() => `blob:mock-${Math.random()}`) as unknown as typeof URL.createObjectURL;
}
URL.revokeObjectURL = (() => undefined) as typeof URL.revokeObjectURL;

// jsdom has no ResizeObserver — Recharts' ResponsiveContainer needs one.
// A no-op implementation is enough: the chart just never "resizes".
if (typeof ResizeObserver === "undefined") {
  globalThis.ResizeObserver = class ResizeObserver {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver;
}
