import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

// Short names for what the server sends about a question to an agent. docs/architecture/api.md says what each
// means.
export type AskPage = Schemas['AskPage'];
export type CanAnswer = Schemas['CanAnswer'];
export type Talk = Schemas['Talk'];
export type TalkLine = Schemas['TalkLine'];
export type AnswerSource = Schemas['AnswerSource'];
export type NewQuestion = Schemas['NewQuestion'];

/** Whom the owner can ask, and what was asked lately. */
export const askQuery = queryOptions({
  queryKey: ['ask'],
  queryFn: async (): Promise<AskPage> => use(await ask(api.GET('/api/v1/ask'))),
  retry: false,
  networkMode: 'always',
});

/** One talk, by its last question. Whether there is one is part of the answer, because a link can be old. */
export const talkQuery = (id: string) =>
  queryOptions({
    queryKey: ['talk', id],
    queryFn: async (): Promise<Talk | null> => {
      const answer = await ask(api.GET('/api/v1/ask/{id}', { params: { path: { id } } }));
      return answer.failure === 'not-found' ? null : use(answer);
    },
    retry: false,
    networkMode: 'always',
  });

export async function askAgent(question: NewQuestion): Promise<Talk> {
  return use(await ask(api.POST('/api/v1/ask', { body: question })));
}
