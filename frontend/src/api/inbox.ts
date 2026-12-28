import { queryOptions } from '@tanstack/react-query';

import { ask, type Failure } from './ask';
import { makeClient } from './client';
import type { AnsweredQuestion, Choice, Inbox, InboxPaths } from './inbox-contract';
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

/** Never sent again by itself: a yes that arrives late could be out of date (F21). */
export async function answerQuestion(id: string, choice: Choice): Promise<AnsweredQuestion> {
  const request = api.POST('/api/v1/questions/{id}/answer', {
    params: { path: { id } },
    body: { choice },
  });
  return use(await ask(request));
}

export async function undoAnswer(id: string): Promise<Inbox> {
  return use(await ask(api.POST('/api/v1/questions/{id}/undo', { params: { path: { id } } })));
}
