import { expect, test } from 'vitest';

import { api } from './client';

/** A server that gives one answer, and remembers what it was asked. */
function server(status: number, body: unknown) {
  const asked: string[] = [];
  const fetch = (request: Request) => {
    asked.push(`${request.method} ${new URL(request.url).pathname}`);
    return Promise.resolve(Response.json(body, { status }));
  };
  return { asked, fetch };
}

test('an answer arrives with its type', async () => {
  const { asked, fetch } = server(200, { status: 'ok' });
  const { data } = await api.GET('/api/v1/health', { fetch });
  expect(asked).toEqual(['GET /api/v1/health']);
  expect(data?.status).toBe('ok');
});

test('an error arrives in words for the screen', async () => {
  const { fetch } = server(500, {
    type: 'server-error',
    title: 'What happened',
    action: 'What to do',
  });
  const { data, error } = await api.GET('/api/v1/health', { fetch });
  expect(data).toBeUndefined();
  expect(error?.type).toBe('server-error');
  expect(error?.title).toBe('What happened');
  expect(error?.action).toBe('What to do');
});

test('an address that the server does not have is a type error', async () => {
  const { fetch } = server(404, {});
  // @ts-expect-error -- the api has no such address
  await api.GET('/api/v1/nothing-here', { fetch });
});
