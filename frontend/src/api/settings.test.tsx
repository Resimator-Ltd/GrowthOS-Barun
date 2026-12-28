import { QueryClient, QueryClientProvider, useQuery } from '@tanstack/react-query';
import { renderHook } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { expect, test } from 'vitest';

import { fakeServer } from '../testing/server';
import { settingsQuery } from './settings';

const { server } = fakeServer();

/** The menu can appear in the moment between a failure and the page that tells of it. If it asked
 * again by itself, nobody would see the answer, and "Try again" would mean nothing. */
test('a part of the page that appears after a failure does not ask again by itself', async () => {
  let asked = 0;
  server.use(
    http.get('*/api/v1/settings', () => {
      asked += 1;
      return HttpResponse.error();
    }),
  );
  const client = new QueryClient();
  await expect(client.query(settingsQuery)).rejects.toThrow();
  const { result } = renderHook(() => useQuery(settingsQuery), {
    wrapper: ({ children }) => (
      <QueryClientProvider client={client}>{children}</QueryClientProvider>
    ),
  });
  await new Promise((done) => setTimeout(done, 100));
  expect(asked).toBe(1);
  expect(result.current.isError).toBe(true);
});
