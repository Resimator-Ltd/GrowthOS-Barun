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
export type WrittenTask = Schemas['WrittenTask'];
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

/** The agent that answered writes a task of its answer. Asked again, it goes on with the one there is. */
export async function makeTask(answer: string): Promise<Talk> {
  return use(await ask(api.POST('/api/v1/ask/{id}/task', { params: { path: { id: answer } } })));
}

/** What was said about a question of an agent before it is answered. Nothing when nothing was asked. */
export const askedBackQuery = (question: string) =>
  queryOptions({
    // With the talks, so that it hears when something is said.
    queryKey: ['talk', 'question', question],
    queryFn: async (): Promise<Talk | null> => {
      const params = { path: { id: question } };
      return use(await ask(api.GET('/api/v1/questions/{id}/ask', { params }))).talk;
    },
    retry: false,
    networkMode: 'always',
  });

/** Asks whoever asked. It is no answer to the question. */
export async function askBack(question: string, text: string): Promise<Talk> {
  const params = { path: { id: question } };
  return use(await ask(api.POST('/api/v1/questions/{id}/ask', { params, body: { text } })));
}
