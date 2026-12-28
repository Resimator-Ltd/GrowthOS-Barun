import createClient from 'openapi-fetch';

import type { components, paths } from './schema';

/** The server. Its addresses and answers are typed from the Rust code: see `just contract`. */
export const api = createClient<paths>({
  baseUrl: window.location.origin,
  // Looked up at each call, so that a test can stand in for the server.
  fetch: (request) => window.fetch(request),
});

export type Problem = components['schemas']['Problem'];
