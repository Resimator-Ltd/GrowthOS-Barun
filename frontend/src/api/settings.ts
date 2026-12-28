import { queryOptions, useMutation, useQueryClient } from '@tanstack/react-query';

import { ask, type Failure } from './ask';
import { api } from './client';
import type { components } from './schema';

type OwnerSettings = components['schemas']['OwnerSettings'];
export type Look = OwnerSettings['look'];

/** The server gave no answer that can be used. */
export class NoAnswer extends Error {
  readonly failure: Failure;
  constructor(failure: Failure) {
    super(`the server did not answer as it should: ${failure}`);
    this.failure = failure;
  }
}

export function isSignedOut(error: unknown): boolean {
  return error instanceof NoAnswer && error.failure === 'not-signed-in';
}

/** The owner's settings. Who gets an answer to this is signed in, so it also says who is here. */
export const settingsQuery = queryOptions({
  queryKey: ['settings'],
  queryFn: async (): Promise<OwnerSettings> => {
    const answer = await ask(api.GET('/api/v1/settings'));
    if (answer.failure !== null) throw new NoAnswer(answer.failure);
    if (!answer.data) throw new NoAnswer('no-answer');
    return answer.data;
  },
  // It is asked again often enough, and the page has to say at once when there is no answer. That
  // holds without a network too, when the library would rather wait.
  retry: false,
  networkMode: 'always',
});

/** Changes the look at once, and takes it back if the server did not keep it. */
export function useChangeLook() {
  const client = useQueryClient();
  return useMutation({
    networkMode: 'always',
    mutationFn: async (look: Look) => {
      const { failure } = await ask(api.PATCH('/api/v1/settings', { body: { look } }));
      if (failure !== null) throw new NoAnswer(failure);
    },
    onMutate: async (look) => {
      // An older answer that is still on its way would undo it.
      await client.cancelQueries(settingsQuery);
      const before = client.getQueryData(settingsQuery.queryKey);
      if (before) client.setQueryData(settingsQuery.queryKey, { ...before, look });
      return before;
    },
    onError: (_error, _look, before) => {
      if (before) client.setQueryData(settingsQuery.queryKey, before);
    },
  });
}
