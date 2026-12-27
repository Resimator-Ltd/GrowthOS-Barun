import createClient from 'openapi-fetch';

import type { components, paths } from './schema';

/** The server. Its addresses and answers are typed from the Rust code: see `just contract`. */
export const api = createClient<paths>({ baseUrl: window.location.origin });

export type Problem = components['schemas']['Problem'];
