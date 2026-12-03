/**
 * Test render helper: mounts the app's provider tree (TanStack Query +
 * Router + Toasts) around any component, like `App.tsx` does in the real
 * app. `queryClient` is exposed so tests can seed/invalidate caches.
 */
import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { MemoryRouter } from "react-router-dom";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

import { ToastProvider } from "@/components/ui/toast";

export function makeTestQueryClient() {
  // No retries in tests: failures surface immediately.
  return new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false },
    },
  });
}

export function renderWithProviders(
  ui: ReactElement,
  { path = "/", queryClient }: { path?: string; queryClient?: QueryClient } = {},
) {
  const client = queryClient ?? makeTestQueryClient();
  const result = render(
    <QueryClientProvider client={client}>
      <ToastProvider>
        <MemoryRouter initialEntries={[path]}>{ui}</MemoryRouter>
      </ToastProvider>
    </QueryClientProvider>,
  );
  return { ...result, queryClient: client };
}
