import createClient from 'openapi-fetch';

import type { components, paths } from './schema';

/** A server that has not answered by now is not going to. It gives up after 5 seconds itself. */
const LONGEST = 10_000;

function afterAWhile(): AbortSignal {
  const late = new AbortController();
  setTimeout(() => {
    late.abort();
  }, LONGEST);
  return late.signal;
}

export function makeClient<Paths extends object>() {
  return createClient<Paths>({
    baseUrl: window.location.origin,
    // Looked up at each call, so that a test can stand in for the server.
    fetch: (request) => window.fetch(request, { signal: afterAWhile() }),
  });
}

/** The server. Its addresses and answers are typed from the Rust code: see `just contract`. */
export const api = makeClient<paths>();

export type Problem = components['schemas']['Problem'];
