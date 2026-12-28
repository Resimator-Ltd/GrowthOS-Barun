import { act, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, expect, test, vi } from 'vitest';

import { FakeEvents, show } from '../testing/events';
import { answers, inbox, whole } from '../testing/inbox';
import { renderAt } from '../testing/render';
import { fakeServer, problem } from '../testing/server';

const { server, state } = fakeServer();
afterEach(() => {
  vi.useRealTimers();
});

const menu = () => within(screen.getByRole('navigation', { name: 'Main' }));
/** The menu counts this many questions. */
const waiting = (count: number) =>
  waitFor(() => {
    const { textContent } = menu().getByRole('button', { name: /^Inbox/ });
    expect(textContent).toContain(String(count));
  });

/** Opens a page with nothing in the inbox, and gives its stream. */
async function openPage(address: string) {
  renderAt(address);
  await waitFor(() => {
    expect(FakeEvents.live).toHaveLength(1);
  });
  await menu().findByRole('button', { name: 'Inbox' });
  const [stream] = FakeEvents.live;
  if (!stream) throw new Error('no stream');
  return stream;
}

test('a question that comes is counted at once, on every page', async () => {
  const stream = await openPage('/map');
  expect(new URL(stream.url, 'http://x').pathname).toBe('/api/v1/events');
  state.inbox = inbox;
  stream.says('question.created');
  await waiting(state.inbox.open.length);
});

test('a question that was answered elsewhere leaves at once', async () => {
  state.inbox = inbox;
  renderAt('/inbox');
  await waiting(state.inbox.open.length);
  state.inbox = { ...state.inbox, open: state.inbox.open.slice(1) };
  FakeEvents.live[0]?.says('question.answered');
  await waiting(state.inbox.open.length);
});

test('the page of a question that was answered elsewhere says so at once', async () => {
  const [question, answered] = [whole['ad-budget'], answers['ad-budget yes']];
  if (!question || !answered) throw new Error('no example');
  state.whole = { 'ad-budget': question };
  const stream = await openPage('/inbox/ad-budget');
  await screen.findByRole('heading', { level: 1, name: question.question });
  expect(screen.queryByText('You said yes')).toBeNull();
  state.whole = {
    'ad-budget': { ...question, answered: { ...answered, choice: 'yes', always: false } },
  };
  stream.says('question.answered');
  expect(await screen.findByText('You said yes')).toBeTruthy();
});

test('Overview counts the agents that work at once', async () => {
  const stream = await openPage('/overview');
  const working = () => document.querySelector('.go-strip')?.textContent;
  await waitFor(() => {
    expect(working()).toContain('Agents working1');
  });
  state.facts = { ...state.facts, agentsWorking: 0 };
  stream.says('stop.changed');
  await waitFor(() => {
    expect(working()).toContain('Agents working0');
  });
});

test('R-09: a stop from another page shows at once', async () => {
  const stream = await openPage('/settings');
  await screen.findByRole('button', { name: 'Stop all agents' });
  const team = { id: 'a', name: 'Marketing', agents: 2, stopped: true };
  state.stop = { stopped: 2, of: 2, stoppedAt: '2026-12-25T08:26:00Z', teams: [team] };
  stream.says('stop.changed');
  expect(await screen.findByText(/All 2 agents are stopped/)).toBeTruthy();
});

test('what happened while the stream was away is asked for when it is back', async () => {
  const stream = await openPage('/map');
  stream.breaks();
  state.inbox = inbox;
  stream.says('open');
  await waiting(state.inbox.open.length);
});

test('a stream that breaks shows at once whether the server is away', async () => {
  const stream = await openPage('/map');
  stream.breaks();
  await act(() => new Promise((done) => setTimeout(done, 100)));
  expect(screen.queryByText('Connection lost')).toBeNull();
  server.use(http.get('*/api/v1/settings', () => HttpResponse.error()));
  stream.breaks();
  expect(await screen.findByText('Connection lost')).toBeTruthy();
  server.resetHandlers();
  stream.says('open');
  await waitFor(() => {
    expect(screen.queryByText('Connection lost')).toBeNull();
  });
});

test('nothing is heard before the server says who is here', async () => {
  server.use(http.get('*/api/v1/settings', () => delay('infinite')));
  renderAt('/map');
  await screen.findByRole('navigation', { name: 'Main' });
  expect(FakeEvents.opened).toHaveLength(0);
});

test('a stream that breaks is left to the browser, which opens it again', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const stream = await openPage('/map');
  stream.breaks();
  await act(() => vi.advanceTimersByTimeAsync(31_000));
  expect(FakeEvents.opened).toEqual([stream]);
});

test('a stream that ends with the session leads to the sign-in page', async () => {
  const stream = await openPage('/map');
  state.signedIn = false;
  server.use(http.get('*/api/v1/settings', () => problem(401, 'not-signed-in')));
  stream.breaks();
  await waitFor(() => {
    expect(screen.queryByRole('navigation', { name: 'Main' })).toBeNull();
  });
  expect(FakeEvents.live).toHaveLength(0);
});

test('a stream that was refused is opened again after a while', async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const stream = await openPage('/map');
  stream.breaks(true);
  expect(FakeEvents.live).toHaveLength(0);
  await act(() => vi.advanceTimersByTimeAsync(31_000));
  expect(FakeEvents.live).toHaveLength(1);
});

test('a page that nobody sees holds no stream', async () => {
  await openPage('/map');
  show(false);
  expect(FakeEvents.live).toHaveLength(0);
  state.inbox = inbox;
  show(true);
  expect(FakeEvents.live).toHaveLength(1);
  FakeEvents.live[0]?.says('open');
  await waiting(state.inbox.open.length);
});

/** Counts how often the inbox is asked for, and answers with what was true at that moment. */
function slowInbox(time: number) {
  const asked = { times: 0, open: 0, most: 0 };
  server.use(
    http.get('*/api/v1/questions', async () => {
      const then = state.inbox;
      asked.times += 1;
      asked.open += 1;
      asked.most = Math.max(asked.most, asked.open);
      await delay(time);
      asked.open -= 1;
      return HttpResponse.json(then);
    }),
  );
  return asked;
}

test('many events at once are few questions, and the answers still land between them', async () => {
  const stream = await openPage('/map');
  const asked = slowInbox(100);
  state.inbox = inbox;
  const saying = setInterval(() => {
    stream.says('question.created');
  }, 20);
  try {
    // While the events go on.
    await waiting(state.inbox.open.length);
    expect(asked.most).toBe(1);
    expect(asked.times).toBeLessThan(4);
  } finally {
    clearInterval(saying);
  }
});

test('the last of many events is not forgotten', async () => {
  const stream = await openPage('/map');
  slowInbox(100);
  stream.says('question.created');
  await act(() => new Promise((done) => setTimeout(done, 50)));
  state.inbox = inbox;
  stream.says('question.created');
  await waiting(state.inbox.open.length);
});

test('an event while the first answer is on its way is not lost', async () => {
  const asked = slowInbox(300);
  renderAt('/map');
  await waitFor(() => {
    expect(asked.times).toBe(1);
    expect(FakeEvents.live).toHaveLength(1);
  });
  state.inbox = inbox;
  FakeEvents.live[0]?.says('question.created');
  await waiting(state.inbox.open.length);
});

test('a quick server is not asked for every single event either', async () => {
  const stream = await openPage('/map');
  const asked = slowInbox(0);
  for (let count = 0; count < 20; count += 1) {
    stream.says('question.created');
    await act(() => new Promise((done) => setTimeout(done, 20)));
  }
  expect(asked.times).toBeGreaterThan(0);
  expect(asked.times).toBeLessThan(5);
});

test('R-09: a stop shows at once, also while the inbox gets no answer', async () => {
  const stream = await openPage('/settings');
  await screen.findByRole('button', { name: 'Stop all agents' });
  server.use(http.get('*/api/v1/questions', () => delay('infinite')));
  stream.says('question.created');
  await act(() => new Promise((done) => setTimeout(done, 300)));
  const team = { id: 'a', name: 'Marketing', agents: 2, stopped: true };
  state.stop = { stopped: 2, of: 2, stoppedAt: '2026-12-25T08:26:00Z', teams: [team] };
  stream.says('stop.changed');
  expect(await screen.findByText(/All 2 agents are stopped/)).toBeTruthy();
});
