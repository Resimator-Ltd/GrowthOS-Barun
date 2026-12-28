import { queryOptions } from '@tanstack/react-query';

import { ask, type Failure } from './ask';
import { api } from './client';
import type { components } from './schema';

export type OwnerSettings = components['schemas']['OwnerSettings'];
export type Look = OwnerSettings['look'];

/** The server gave no answer that can be used. */
export class NoAnswer extends Error {
  readonly failure: Failure;
  /** What the server said about it, for a refusal that it explains. */
  readonly reason: string | null;
  constructor(failure: Failure, reason: string | null = null) {
    super(`the server did not answer as it should: ${failure}`);
    this.failure = failure;
    this.reason = reason;
  }
}

export function isSignedOut(error: unknown): boolean {
  return error instanceof NoAnswer && error.failure === 'not-signed-in';
}

function use(answer: Awaited<ReturnType<typeof ask<OwnerSettings>>>): OwnerSettings {
  if (answer.failure !== null) throw new NoAnswer(answer.failure);
  if (!answer.data) throw new NoAnswer('no-answer');
  return answer.data;
}

/** The owner's settings. Who gets an answer to this is signed in, so it also says who is here. What
 * is kept under this key is only ever what the server said, with the time it said it. */
export const settingsQuery = queryOptions({
  queryKey: ['settings'],
  queryFn: async () => use(await ask(api.GET('/api/v1/settings'))),
  // The page asks before it opens, and the menu asks again while it is open. Nothing else does, not
  // a part of the page that appears, nor a failure by itself.
  retry: false,
  retryOnMount: false,
  refetchOnMount: false,
  // The page has to say at once when there is no answer. That holds without a network too, when the
  // library would rather wait.
  networkMode: 'always',
});

export async function changeLook(look: Look): Promise<OwnerSettings> {
  return use(await ask(api.PATCH('/api/v1/settings', { body: { look } })));
}
