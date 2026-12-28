import { delay, http, HttpResponse } from 'msw';

import type { Choice } from '../api/inbox-contract';
import { answers, inbox, whole } from './inbox';
import { type fakeServer, problem } from './server';

type Fake = ReturnType<typeof fakeServer>;

/** The server of the inbox: it remembers what was answered and what was taken back. */
export function answering(fake: Fake) {
  const { server, state } = fake;
  state.inbox = structuredClone(inbox);
  state.whole = structuredClone(whole);
  answering.undo(fake);
  server.use(
    http.post<{ id: string }, { choice: Choice; always?: true }>(
      '*/api/v1/questions/:id/answer',
      async ({ params: { id }, request }) => {
        const { choice, always } = await request.json();
        await delay(state.slow);
        state.asked.push({ path: `answer ${id}`, body: always ? `${choice}, always` : choice });
        const answered = answers[`${id} ${choice}`];
        if (!answered) return problem(404, 'not-found');
        state.inbox.open = state.inbox.open.filter((one) => one.id !== id);
        state.inbox.answeredToday = [answered, ...state.inbox.answeredToday];
        const question = state.whole[id];
        if (question) question.answered = { ...answered, choice, always: always ?? false };
        return HttpResponse.json(answered);
      },
    ),
  );
}

answering.undo = ({ server, state }: Fake) => {
  server.use(
    http.post<{ id: string }>('*/api/v1/questions/:id/undo', ({ params: { id } }) => {
      state.asked.push({ path: `undo ${id}`, body: null });
      state.inbox.answeredToday = state.inbox.answeredToday.filter((one) => one.id !== id);
      state.inbox.open = inbox.open.filter(
        (one) => one.id === id || state.inbox.open.some((other) => other.id === one.id),
      );
      const question = state.whole[id];
      if (question) question.answered = null;
      return HttpResponse.json(state.inbox);
    }),
  );
};
