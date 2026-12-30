import type { Problem } from './client';

/** Why there is no answer: a problem the server named, or nothing that we can read. */
export type Failure = Problem['type'] | 'no-answer';

type Answer<Data> = { failure: null; data: Data } | { failure: Failure; reason: string | null };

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
  'task-changed': true,
  'memory-changed': true,
  'models-changed': true,
  'focus-changed': true,
  'model-refused': true,
  'paused-again': true,
  'key-refused': true,
  'key-without-money': true,
  'key-not-allowed': true,
  'key-for-many-workspaces': true,
  'provider-silent': true,
  'provider-connected': true,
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
    const failure = nameOf(error);
    return { failure, reason: reasonOf(failure, error) };
  } catch {
    return { failure: 'no-answer', reason: null };
  }
}

function nameOf(error: unknown): Failure {
  if (typeof error !== 'object' || error === null || !('type' in error)) return 'no-answer';
  const { type } = error;
  return typeof type === 'string' && Object.hasOwn(known, type)
    ? (type as Problem['type'])
    : 'no-answer';
}

/** Refusals of what the owner said. The server knows best why, and its words are listed in F44, F51 and F52. */
const refusals: Failure[] = [
  'already-answered',
  'question-expired',
  'question-changed',
  'agents-stopped',
  'not-answered',
  'undo-over',
  'cannot-be-taken-back',
  'task-changed',
  'memory-changed',
  'models-changed',
  'model-refused',
  'paused-again',
  'key-refused',
  'key-without-money',
  'key-not-allowed',
  'key-for-many-workspaces',
  'provider-silent',
  'provider-connected',
];

function reasonOf(failure: Failure, error: unknown): string | null {
  if (!refusals.includes(failure)) return null;
  const { title, action } = error as Partial<Problem>;
  return typeof title === 'string' && typeof action === 'string' ? `${title}. ${action}` : null;
}
