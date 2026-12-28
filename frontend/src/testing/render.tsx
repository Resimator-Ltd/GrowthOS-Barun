import { createMemoryHistory, RouterProvider } from '@tanstack/react-router';
import { render } from '@testing-library/react';

import { makeRouter } from '../router';

/** Opens the app at an address, as the browser would. */
export function renderAt(address: string) {
  const router = makeRouter(createMemoryHistory({ initialEntries: [address] }));
  render(<RouterProvider router={router} />);
  return { location: () => router.state.location.pathname };
}
