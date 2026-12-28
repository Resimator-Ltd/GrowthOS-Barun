import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

// Short names for what the server sends about a task. docs/architecture/api.md says what each means.
export type OneTask = Schemas['OneTask'];
export type TaskStep = Schemas['TaskStep'];
export type TaskProof = Schemas['TaskProof'];

/** One task. Whether there is one is part of the answer, because a link can be old. */
export const taskQuery = (id: string) =>
  queryOptions({
    queryKey: ['task', id],
    queryFn: async (): Promise<OneTask | null> => {
      const answer = await ask(api.GET('/api/v1/tasks/{id}', { params: { path: { id } } }));
      return answer.failure === 'not-found' ? null : use(answer);
    },
    retry: false,
    networkMode: 'always',
  });

// Each names the try that the owner looked at, so that nothing is said to a later one.

export async function sendBack({ id, round }: OneTask, text: string): Promise<OneTask> {
  const request = api.POST('/api/v1/tasks/{id}/send-back', {
    params: { path: { id } },
    body: { text, round },
  });
  return use(await ask(request));
}

export async function undoSendBack({ id, round }: OneTask): Promise<OneTask> {
  const request = api.POST('/api/v1/tasks/{id}/undo-send-back', {
    params: { path: { id } },
    body: { round },
  });
  return use(await ask(request));
}

export async function tryAgain({ id, round }: OneTask): Promise<OneTask> {
  const request = api.POST('/api/v1/tasks/{id}/try-again', {
    params: { path: { id } },
    body: { round },
  });
  return use(await ask(request));
}
