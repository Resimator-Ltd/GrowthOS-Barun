import { act, fireEvent, screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Talk, TalkLine } from '../../api/asking';
import { answeringBack, askedBack } from '../../testing/asking';
import { FakeEvents } from '../../testing/events';
import { now, whole } from '../../testing/inbox';
import { answering } from '../../testing/questions';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now, shouldAdvanceTime: true });
  answering(fake);
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const field = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Your question' });
const send = (text: string) => {
  fireEvent.change(field(), { target: { value: text } });
  const { form } = field();
  if (form === null) throw new Error('the field is in no form');
  fireEvent.submit(form);
};
const lines = () =>
  [...document.querySelectorAll('.question-ask ol > li')].map((line) => line.className);
const why = 'What if the two new customers were a lucky week?';
const first: TalkLine = {
  who: null,
  kind: 'question',
  text: why,
  at: '2026-12-25T10:16:00+02:00',
};

async function open(talk?: Talk) {
  const known = answeringBack(fake, talk);
  renderAt('/inbox/ad-budget');
  await screen.findByRole('heading', { level: 1, name: whole['ad-budget']?.question ?? '' });
  await pass(600);
  return known;
}

test('R1-Question-AskBack: what was asked before the answer, how it was found and where from', async () => {
  await open(askedBack);
  screen.getByRole('heading', { level: 2, name: 'Ask before you answer' });
  expect(lines()).toEqual(['go-you', '', '']);
  screen.getByText(why);
  screen.getByText(/^Over eight weeks it is 6 customers/);
  screen.getByText('Google Ads, the last eight weeks');
  expect(field().placeholder).toBe('Ask Clara');
  expect(field().maxLength).toBe(2000);
});

test('"Ask Clara" leads to the field', async () => {
  await open();
  press('Ask Clara');
  expect(document.activeElement).toBe(field());
});

test('F16: asking answers nothing, and the question stays open until the same time', async () => {
  const known = await open();
  send(why);
  await screen.findByText('Looking it up');
  await waitFor(() => {
    expect(state.asked).toEqual([{ path: 'ask about ad-budget', body: why }]);
  });
  screen.getByRole('button', { name: 'Raise to €600' });
  screen.getByText('needs your answer by 12:00');
  known.talk = askedBack;
  FakeEvents.live[0]?.says('talk.line');
  await screen.findByText(/^Over eight weeks it is 6 customers/);
  expect(screen.queryByText('Looking it up')).toBeNull();
});

test('after the answer the talk can still be read, and nothing more is asked', async () => {
  await open(askedBack);
  press('Raise to €600');
  await screen.findByRole('heading', { name: 'You said yes' });
  screen.getByText(why);
  expect(screen.queryByRole('textbox')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Ask Clara' })).toBeNull();
});

test('a question that is on its way stands there, and is not sent twice', async () => {
  await open();
  const going = new EventTarget();
  const waits = new Promise((resolve) => {
    going.addEventListener('go', resolve);
  });
  server.use(
    http.post('*/api/v1/questions/:id/ask', async ({ request }) => {
      state.asked.push({ path: 'ask', body: await request.json() });
      await waits;
      return HttpResponse.json(askedBack);
    }),
  );
  send(why);
  await screen.findByText('Looking it up');
  screen.getByText(why);
  expect(field().readOnly).toBe(true);
  send('And another one?');
  await pass(100);
  expect(state.asked).toEqual([{ path: 'ask', body: { text: why } }]);
  going.dispatchEvent(new Event('go'));
  await screen.findByText(/^Over eight weeks it is 6 customers/);
  expect(state.asked).toHaveLength(1);
  expect(field().readOnly).toBe(false);
});

test('when the time is over nothing more is asked', async () => {
  const question = state.whole['ad-budget'];
  if (!question) throw new Error('no question');
  question.expired = { at: '2026-12-25T10:00:00+02:00', text: 'Clara keeps €450.' };
  await open(askedBack);
  screen.getByText(why);
  expect(screen.queryByRole('textbox')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Ask Clara' })).toBeNull();
});

test('after the answer there is no empty box', async () => {
  await open();
  press('Raise to €600');
  await screen.findByRole('heading', { name: 'You said yes' });
  expect(screen.queryByText('Ask before you answer')).toBeNull();
});

test('a failure can be asked again, but not after the answer', async () => {
  const failure = {
    who: null,
    kind: 'failure',
    text: 'No AI model is set for this work.',
    at: '2026-12-25T10:17:00+02:00',
  } as const;
  const [first] = askedBack.lines;
  if (!first) throw new Error('no question');
  await open({ ...askedBack, state: 'failed', lines: [first, failure], sources: [] });
  screen.getByText('No AI model is set for this work.');
  press('Try again');
  await waitFor(() => {
    expect(state.asked).toEqual([{ path: 'ask about ad-budget', body: why }]);
  });
  expect(document.activeElement).toBe(field());
});

test('when it is over there is nothing to press under a failure', async () => {
  const [first] = askedBack.lines;
  if (!first) throw new Error('no question');
  const failure = { ...first, kind: 'failure', text: 'No AI model is set for this work.' } as const;
  await open({ ...askedBack, state: 'failed', lines: [first, failure], sources: [] });
  press('Raise to €600');
  await screen.findByRole('heading', { name: 'You said yes' });
  screen.getByText('No AI model is set for this work.');
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
});

test('a question that did not arrive is not lost', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/ask', () => problem(500, 'server-error'), { once: true }),
  );
  send(why);
  await screen.findByText('Your question was not sent');
  screen.getByText(why);
  press('Try again');
  await screen.findByText('Looking it up');
  await waitFor(() => {
    expect(state.asked).toEqual([{ path: 'ask about ad-budget', body: why }]);
  });
  expect(screen.queryByText('Your question was not sent')).toBeNull();
});

test('a question that arrived although nobody said so is not offered again', async () => {
  const known = await open();
  server.use(
    http.post(
      '*/api/v1/questions/:id/ask',
      () => {
        known.talk = askedBack;
        return HttpResponse.error();
      },
      { once: true },
    ),
  );
  send(why);
  await screen.findByText(/^Over eight weeks it is 6 customers/);
  await pass(600);
  expect(screen.queryByText('Your question may not be sent')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
  // Also when another window asks something after it.
  known.talk = {
    ...askedBack,
    id: 'later',
    lines: [...askedBack.lines, { ...first, text: 'And now?' }],
  };
  FakeEvents.live[0]?.says('talk.line');
  await screen.findByText('And now?');
  expect(screen.queryByText('Your question may not be sent')).toBeNull();
});

test('why an earlier question got no answer stands after it', async () => {
  const failure = { ...first, kind: 'failure', text: 'No AI model is set for this work.' } as const;
  await open({ ...askedBack, lines: [{ ...first, text: 'Was it?' }, failure, ...askedBack.lines] });
  screen.getByText('No AI model is set for this work.');
  expect(lines()).toEqual(['go-you', '', 'go-you', '', '']);
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
});

test('a question that may not have arrived is offered again', async () => {
  await open(askedBack);
  server.use(http.post('*/api/v1/questions/:id/ask', () => HttpResponse.error(), { once: true }));
  // The same words stand there already, from before.
  send(why);
  await screen.findByText('Your question may not be sent');
  await pass(600);
  screen.getByText('Your question may not be sent');
});

test('an answer that is faster than the reply is shown', async () => {
  const known = await open();
  server.use(
    http.post('*/api/v1/questions/:id/ask', () => {
      known.talk = askedBack;
      return HttpResponse.json({
        ...askedBack,
        state: 'looking',
        lines: askedBack.lines.slice(0, 1),
      });
    }),
  );
  send(why);
  await screen.findByText(/^Over eight weeks it is 6 customers/);
  expect(screen.queryByText('Looking it up')).toBeNull();
});

test('what was typed is still there after an answer that is taken back', async () => {
  await open();
  fireEvent.change(field(), { target: { value: 'half typed' } });
  press('Raise to €600');
  await screen.findByRole('heading', { name: 'You said yes' });
  expect(screen.queryByRole('textbox')).toBeNull();
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (undo) fireEvent.click(undo);
  await screen.findByRole('button', { name: 'Raise to €600' });
  expect(field().value).toBe('half typed');
});

test('when only the talk does not come, the question can still be answered', async () => {
  answeringBack(fake);
  server.use(http.get('*/api/v1/questions/:id/ask', () => HttpResponse.error()));
  renderAt('/inbox/ad-budget');
  await screen.findByText('Connection lost');
  screen.getByRole('button', { name: 'Raise to €600' });
  const known = answeringBack(fake, askedBack);
  expect(known.talk).toBe(askedBack);
  press('Try again');
  await screen.findByText(why);
});
