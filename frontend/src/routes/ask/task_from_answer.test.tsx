import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Talk } from '../../api/asking';
import { at1015 } from '../../testing/agents';
import { answering, page, talks, turned } from '../../testing/asking';
import { FakeEvents } from '../../testing/events';
import { whole } from '../../testing/inbox';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: at1015, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const WORDS = 'Task for Clara: stop the social ads and move €190 to search ads.';
const TOAST = 'Task written for Clara. It waits for your yes.';
const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const main = () => within(screen.getByRole('main'));
const lines = () => main().getAllByRole('listitem');
const asked = () => state.asked.map(({ path }) => path);
const buttons = () =>
  [...document.querySelectorAll('.ask-actions .go-btn')].map((one) => one.textContent);
const pink = () => document.querySelectorAll('main .go-btn-turn').length;
const field = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Your question' });

async function open(talk: Talk, address = `/ask?talk=${talk.id}`) {
  const now = answering(fake, page, talk);
  const at = renderAt(address);
  await screen.findByRole('heading', { level: 1, name: 'Ask' });
  await pass(600);
  return { ...at, now };
}

/** The server keeps the answer of the owner, and both talks. */
function decides(now: { talk: Talk | null }) {
  server.use(
    http.get<{ id: string }>('*/api/v1/ask/:id', ({ params: { id } }) =>
      HttpResponse.json(id === 'ads' ? talks.answered : now.talk),
    ),
    http.post<{ id: string }>('*/api/v1/questions/:id/answer', async ({ request, params }) => {
      state.asked.push({ path: `answer ${params.id}`, body: await request.json() });
      now.talk = turned({ state: 'over' });
      return HttpResponse.json({
        id: params.id,
        text: 'The task does not start.',
        short: 'Task for Clara left',
        choice: 'no',
        answeredAt: '2026-12-25T10:19:00+02:00',
        undoUntil: null,
      });
    }),
  );
}

test('R3-Ask-Answer: an answer can be turned into a task, or the owner asks more', async () => {
  const { steps } = await open(talks.answered);
  expect(buttons()).toEqual(['Turn this into a task', 'Ask more']);
  press('Ask more');
  expect(document.activeElement).toBe(field());
  press('Turn this into a task');
  await screen.findByText('Writing the task');
  await waitFor(() => {
    expect(steps()).toEqual({ address: '/ask?talk=task', behind: true });
  });
  expect(asked()).toEqual(['task ads']);
  expect(lines()).toHaveLength(4);
  expect(screen.getAllByText('Writing the task')).toHaveLength(1);
  expect(buttons()).toEqual([]);
});

test('R3-Ask-Unknown: how to find out can become a task, or is left', async () => {
  const { steps } = await open(talks.unknown);
  expect(buttons()).toEqual(['Turn this into a task', 'Leave it']);
  press('Leave it');
  await screen.findByText('Ask anything about the company');
  expect(steps().address).toBe('/ask');
  expect(asked()).toEqual([]);
});

test.each(['looking', 'failed'] as const)('without an answer there is no task: %s', async (one) => {
  await open(talks[one]);
  expect(buttons()).toEqual([]);
});

test('R3-Ask-Task: r01 the task waits for the yes of the owner, and says why', async () => {
  const { now, steps } = await open(turned({ state: 'writing' }));
  screen.getByText('Writing the task');
  expect(screen.queryByText('Where this comes from')).toBeNull();
  now.talk = turned({ state: 'asked' });
  FakeEvents.live[0]?.says('talk.line');
  await screen.findByText(`${WORDS} It needs your yes because it moves money.`);
  screen.getByText(TOAST);
  expect(lines()).toHaveLength(4);
  expect(buttons()).toEqual(['Open the question', 'Back to Overview']);
  // R-35: the owner must act.
  expect(pink()).toBe(1);
  expect(document.querySelectorAll('main .go-btn-brand')).toHaveLength(1);
  press('Open the question');
  await waitFor(() => {
    expect(steps().address).toBe('/inbox/social-ads');
  });
});

test('a task that was written before is no news', async () => {
  const { steps } = await open(turned({ state: 'asked' }));
  screen.getByText(`${WORDS} It needs your yes because it moves money.`);
  expect(screen.queryByText(TOAST)).toBeNull();
  press('Back to Overview');
  await waitFor(() => {
    expect(steps().address).toBe('/overview');
  });
});

test('every reason for the yes is told', async () => {
  await open(turned({ state: 'asked', needs: ['message', 'publish'] }));
  screen.getByText(/It needs your yes because it writes to real people and publishes something\.$/);
});

test('three reasons read as one list', async () => {
  await open(turned({ state: 'asked', needs: ['money', 'message', 'publish'] }));
  screen.getByText(/because it moves money, writes to real people and publishes something\.$/);
});

test('undo leaves the task, and the answer is there again', async () => {
  const { now, steps } = await open(turned({ state: 'asked' }));
  decides(now);
  press('Undo');
  await waitFor(() => {
    expect(steps().address).toBe('/ask?talk=ads');
  });
  expect(state.asked).toEqual([{ path: 'answer social-ads', body: { choice: 'no' } }]);
  await waitFor(() => {
    expect(buttons()).toEqual(['Turn this into a task', 'Ask more']);
  });
});

test('an undo that did not arrive says so, and goes out again', async () => {
  const { now, steps } = await open(turned({ state: 'asked' }));
  decides(now);
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => HttpResponse.error(), { once: true }),
  );
  press('Undo');
  await screen.findByText('Your Undo may not have arrived');
  screen.getByText('The connection dropped at 10:15.');
  expect(steps().address).toBe('/ask?talk=task');
  screen.getByText(new RegExp(`^${WORDS}`));
  press('Send again');
  await waitFor(() => {
    expect(steps().address).toBe('/ask?talk=ads');
  });
});

test('an undo that arrived, although its answer was lost, is shown', async () => {
  const { now } = await open(turned({ state: 'asked' }));
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      now.talk = turned({ state: 'over' });
      return HttpResponse.error();
    }),
  );
  press('Undo');
  await screen.findByText(`${WORDS} It does not start.`);
  expect(screen.queryByText('Your Undo may not have arrived')).toBeNull();
});

test('an undo that came after a yes in another window says so', async () => {
  const { now } = await open(turned({ state: 'asked' }));
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      now.talk = turned({ state: 'agreed' });
      return problem(409, 'already-answered');
    }),
  );
  press('Undo');
  await screen.findByText(`${WORDS} You said yes, so it starts soon.`);
  screen.getByText('It was not undone');
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
  screen.getByRole('button', { name: 'Open the question' });
});

test('r01 a yes that failed on the page of the question is not sent as a no', async () => {
  const { now, follow } = await open(turned({ state: 'asked', question: 'ad-budget' }));
  decides(now);
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => HttpResponse.error(), { once: true }),
  );
  state.whole = whole;
  press('Open the question');
  await screen.findByRole('button', { name: 'Raise to €600' });
  await pass(600);
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  act(() => {
    follow('/ask?talk=task');
  });
  await screen.findByText(`${WORDS} It needs your yes because it moves money.`);
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
});

test('a task that began leads to itself', async () => {
  const { steps } = await open(turned({ state: 'started', needs: [] }));
  screen.getByText(`${WORDS} It has started.`);
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  expect(buttons()).toEqual(['Open the task', 'Back to Overview']);
  expect(pink()).toBe(0);
  press('Open the task');
  await waitFor(() => {
    expect(steps().address).toBe('/task/pdf-import');
  });
});

test('after the yes it starts soon', async () => {
  await open(turned({ state: 'agreed' }));
  screen.getByText(`${WORDS} You said yes, so it starts soon.`);
  // The yes can still be undone there.
  expect(buttons()).toEqual(['Open the question', 'Back to Overview']);
  expect(pink()).toBe(0);
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
});

test('r09 after a stop it does not start soon, and the owner is asked again', async () => {
  await open(turned({ state: 'stopped' }));
  screen.getByText(
    `${WORDS} Everything was stopped before it started. You are asked again when the team starts.`,
  );
  expect(buttons()).toEqual(['Back to Overview']);
});

test('a task that does not start can be written again, from the same answer', async () => {
  await open(turned({ state: 'over' }));
  screen.getByText(`${WORDS} It does not start.`);
  expect(buttons()).toEqual(['Turn this into a task', 'Ask more']);
  press('Turn this into a task');
  await screen.findByText('Writing the task');
  await waitFor(() => {
    expect(asked()).toEqual(['task ads']);
  });
});

test('why there is no task stands there, and it can be tried again', async () => {
  await open(turned({ state: 'failed' }));
  const banner = within(screen.getByRole('alert'));
  banner.getByText('There is no task');
  banner.getByText('No AI model is set for this work.');
  expect(buttons()).toEqual([]);
  press('Try again');
  await screen.findByText('Writing the task');
  await waitFor(() => {
    expect(asked()).toEqual(['task ads']);
  });
});

test('a press that did not arrive says so, and can be sent again', async () => {
  const { steps } = await open(talks.answered);
  server.use(http.post('*/api/v1/ask/:id/task', () => HttpResponse.error(), { once: true }));
  press('Turn this into a task');
  await screen.findByText('There may be no task yet');
  expect(screen.queryByText('Writing the task')).toBeNull();
  server.use(
    http.post('*/api/v1/ask/:id/task', () => problem(500, 'server-error'), { once: true }),
  );
  press('Try again');
  await screen.findByText('Try again in a few minutes.');
  screen.getByText('There is no task');
  press('Try again');
  await waitFor(() => {
    expect(steps().address).toBe('/ask?talk=task');
  });
  expect(screen.queryByText('There is no task')).toBeNull();
});

test('while one answer becomes a task, another one has to wait', async () => {
  const { now, follow } = await open(talks.answered);
  const going = new EventTarget();
  const arrived = new Promise((resolve) => {
    going.addEventListener('go', resolve);
  });
  server.use(
    http.post('*/api/v1/ask/:id/task', async () => {
      await arrived;
      return HttpResponse.json(turned({ state: 'writing' }));
    }),
  );
  press('Turn this into a task');
  await screen.findByText('Writing the task');
  now.talk = { ...talks.unknown, id: 'other' };
  act(() => {
    follow('/ask?talk=other');
  });
  const button = await screen.findByRole('button', { name: 'Turn this into a task' });
  expect(button).toHaveProperty('disabled', true);
  going.dispatchEvent(new Event('go'));
  await waitFor(() => {
    expect(button).toHaveProperty('disabled', false);
  });
});

test('the talk goes on after a task, and says what it was', async () => {
  const before = turned({ state: 'started' });
  await open({
    ...before,
    id: 'more',
    task: null,
    lines: [...before.lines, ...talks.unknown.lines],
  });
  expect(lines()[4]?.textContent).toContain(WORDS);
  expect(buttons()).toEqual(['Turn this into a task', 'Ask more']);
});
