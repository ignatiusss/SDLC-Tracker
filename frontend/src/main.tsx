/**
 * Application entry point.
 *
 * Three concerns, in order:
 * 1. `document.documentElement.classList.add("dark")` — dark is the
 *    default theme (UI-020); <html> already carries the class from
 *    index.html, this keeps the two in sync if the tag is ever reset.
 * 2. `StrictMode` — React double-invokes effects in dev to surface
 *    bugs (e.g. a query subscribed twice). No cost in production.
 * 3. `createRoot` — the standard React 18 mount.
 */
import React from "react";
import ReactDOM from "react-dom/client";

import { App } from "./App";
import "./index.css";

document.documentElement.classList.add("dark");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
