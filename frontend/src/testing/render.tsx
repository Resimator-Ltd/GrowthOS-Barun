import { createMemoryHistory, RouterProvider } from '@tanstack/react-router';
import { render } from '@testing-library/react';

import { makeRouter } from '../router';

/** Opens the app at an address, as the browser would. */
export function renderAt(address: string) {
  const router = makeRouter(createMemoryHistory({ initialEntries: [address] }));
  render(<RouterProvider router={router} />);
  return {
    location: () => router.state.location.pathname,
    /** Where the page is, and whether the browser could go back from there. */
    steps: () => ({
      address: router.state.location.href,
      behind: router.history.canGoBack(),
    }),
  };
}
