import { queryOptions } from '@tanstack/react-query';

import { ask, type Failure } from './ask';
import { makeClient } from './client';
import type {
  AnsweredQuestion,
  Choice,
  Facts,
  Inbox,
  InboxPaths,
  WholeQuestion,
} from './inbox-contract';
import { NoAnswer } from './settings';

const api = makeClient<InboxPaths>();

function use<Data>(answer: { failure: null; data: Data | undefined } | { failure: Failure }): Data {
  if (answer.failure !== null) throw new NoAnswer(answer.failure);
  if (answer.data === undefined) throw new NoAnswer('no-answer');
  return answer.data;
}

/** Everything the inbox shows. The menu counts with it too, and asks again while a page is open. */
export const inboxQuery = queryOptions({
  queryKey: ['inbox'],
  queryFn: async (): Promise<Inbox> => use(await ask(api.GET('/api/v1/questions'))),
  // As for the settings: the page says at once when there is no answer.
  retry: false,
  networkMode: 'always',
});

/** What Overview says beside the inbox. */
export const factsQuery = queryOptions({
  queryKey: ['facts'],
  queryFn: async (): Promise<Facts> => use(await ask(api.GET('/api/v1/overview'))),
  retry: false,
  networkMode: 'always',
});

/** One question. Whether there is one is part of the answer, because a link can be old. */
export const questionQuery = (id: string) =>
  queryOptions({
    queryKey: ['question', id],
    queryFn: async (): Promise<WholeQuestion | null> => {
      const answer = await ask(api.GET('/api/v1/questions/{id}', { params: { path: { id } } }));
      return answer.failure === 'not-found' ? null : use(answer);
    },
    retry: false,
    networkMode: 'always',
  });

/** Never sent again by itself: a yes that arrives late could be out of date (F21). */
export async function answerQuestion(
  id: string,
  choice: Choice,
  always = false,
): Promise<AnsweredQuestion> {
  const request = api.POST('/api/v1/questions/{id}/answer', {
    params: { path: { id } },
    body: { choice, ...(always && { always }) },
  });
  return use(await ask(request));
}

export async function undoAnswer(id: string): Promise<Inbox> {
  return use(await ask(api.POST('/api/v1/questions/{id}/undo', { params: { path: { id } } })));
}
