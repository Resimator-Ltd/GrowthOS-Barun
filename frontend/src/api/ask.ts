import type { Problem } from './client';

/** Why there is no answer: a problem the server named, or nothing that we can read. */
export type Failure = Problem['type'] | 'no-answer';

type Answer<Data> = { failure: null; data: Data } | { failure: Failure };

// A type that the server adds makes this an error until it stands here too.
const known = {
  'link-no-longer-works': true,
  'already-answered': true,
  'question-expired': true,
  'question-changed': true,
  'agents-stopped': true,
  'not-answered': true,
  'undo-over': true,
  'cannot-be-taken-back': true,
  'not-an-email-address': true,
  'not-found': true,
  'not-signed-in': true,
  'server-error': true,
  'too-many-tries': true,
  'unreadable-request': true,
} satisfies Record<Problem['type'], true>;

/** Waits for the server. It never throws: no connection, or an answer from something else than our
 * server, is a failure like any other. */
export async function ask<Data>(
  request: Promise<{ data?: Data; error?: unknown; response: Response }>,
): Promise<Answer<Data | undefined>> {
  try {
    const { data, error, response } = await request;
    if (response.ok) return { failure: null, data };
    return { failure: nameOf(error) };
  } catch {
    return { failure: 'no-answer' };
  }
}

function nameOf(error: unknown): Failure {
  if (typeof error !== 'object' || error === null || !('type' in error)) return 'no-answer';
  const { type } = error;
  return typeof type === 'string' && Object.hasOwn(known, type)
    ? (type as Problem['type'])
    : 'no-answer';
}
