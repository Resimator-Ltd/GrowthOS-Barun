import { act, fireEvent, screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { OneAgent } from '../../api/agents';
import { agents, at1015, employing } from '../../testing/agents';
import { FakeEvents } from '../../testing/events';
import { renderAt } from '../../testing/render';
import { fakeServer } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: at1015, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const pick = (name: string) => {
  press('More for Clara');
  fireEvent.click(screen.getByRole('menuitem', { name }));
};
const parts = () =>
  screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const part = (name: string) => {
  const section = screen.getByRole('heading', { level: 2, name }).closest('.go-section');
  if (!(section instanceof HTMLElement)) throw new Error('no such part');
  return within(section);
};
const dialog = (name: string) => within(screen.getByRole('dialog', { name }));
const told = () => state.asked.map(({ path, body }) => (body === null ? path : body));

async function open(agent: OneAgent) {
  employing(fake, agent);
  const page = renderAt(`/agent/${agent.id}`);
  await screen.findByRole('heading', { level: 1, name: 'Clara (Ads manager)' });
  // Nobody presses anything in the first moment.
  await pass(600);
  return page;
}

test('R2-Agent: what she does, what she did and what she may do', async () => {
  const { location } = await open(agents.working);
  screen.getByText('Invoice check, Marketing. Works since 2 October.');
  expect(parts()).toEqual([
    'Now',
    'Results this month',
    'Latest tasks',
    'What Clara may do',
    'Works with',
  ]);
  part('Now').getByText('Working');
  part('Now').getByText('Test a new headline on search ads');
  part('Now').getByText('Started 09:40.');
  part('Results this month').getByText('Tasks with proof');
  part('Results this month').getByText('61');
  expect(
    part('Latest tasks')
      .getAllByRole('button')
      .map((row) => [row.querySelector('b')?.textContent, row.querySelector('em')?.textContent]),
  ).toEqual([
    ['Test a new headline on search ads', 'Running since 09:40'],
    ['Move €60 from social to search', 'Done yesterday. Proof: ad account report'],
    ['Weekly ad report', 'Done Monday. Proof: 4 customers, €447 spent'],
  ]);
  const may = part('What Clara may do');
  may.getByText('Ask');
  may.getByText('Prepares the work and waits for a yes.');
  may.getByText('Money, publishing, messages to real people and live trades always wait for you.');
  part('Works with').getByText('Checks the work');
  // What needs a model, a call or another phase is not there.
  for (const name of ['Ask Clara', 'Call', 'Models', 'What she learned', 'Performance']) {
    expect(screen.queryByText(name)).toBeNull();
  }
  fireEvent.click(part('Now').getByRole('link', { name: 'Open the task' }));
  await vi.waitFor(() => {
    expect(location()).toMatch(/^\/(task\/headline|overview)$/);
  });
});

test('R2-Agent-Waiting: her question stands on top and leads to where it is answered', async () => {
  const { location } = await open(agents.waiting);
  expect(parts()[0]).toBe('Raise the ad budget from €450 to €600?');
  screen.getByText('Raise search ads from €450 to €600 a month, starting today.');
  part('Now').getByText('Waits for you');
  // Pink is only where the owner has to act (R-35), and there once.
  expect(document.querySelectorAll('main .go-btn-turn')).toHaveLength(1);
  press('Open the question');
  await vi.waitFor(() => {
    expect(location()).toMatch(/^\/inbox/);
  });
});

test('R2-Agent-Stuck: why, and the one thing to do', async () => {
  await open(agents.stuck);
  const banner = within(screen.getByRole('alert'));
  banner.getByText('Clara is stuck');
  banner.getByText('Google Ads asks for a new sign-in.');
  banner.getByRole('button', { name: 'Open the task' });
  part('Now').getByText('Stuck');
});

test('an agent with nothing to do says so', async () => {
  await open({ ...agents.working, state: 'idle', task: null, tasks: [], checker: null });
  part('Now').getByText('Nothing to do right now');
  part('Latest tasks').getByText('No tasks yet.');
  expect(screen.queryByRole('heading', { name: 'Works with' })).toBeNull();
});

test('after an emergency stop the page says so, and leads to Settings', async () => {
  const { location } = await open({ ...agents.working, state: 'stopped' });
  screen.getByText('You stopped all agents');
  part('Now').getByText('Stopped');
  press('Open Settings');
  await vi.waitFor(() => {
    expect(location()).toBe('/settings');
  });
});

test('R2-Agent-Permission: the level is changed in words, and says what never changes', async () => {
  await open(agents.working);
  press('Change permission');
  const asks = dialog('What may Clara do alone?');
  const levels = asks.getAllByRole('radio').map((radio) => radio.closest('label')?.textContent);
  expect(levels).toEqual([
    'SuggestIt can only propose.',
    'AskIt prepares the work and waits for a yes.',
    'Act and reportIt does the work and tells you.',
    'ActIt does the work and logs it.',
  ]);
  asks.getByText(
    'Money, publishing, messages to real people and live trades always wait for you, at every level.',
  );
  expect(asks.getByRole<HTMLInputElement>('radio', { name: /^Ask/ }).checked).toBe(true);
  fireEvent.click(asks.getByRole('radio', { name: /^Act and report/ }));
  // Nothing is changed by choosing.
  expect(told()).toEqual([]);
  await pass(600);
  fireEvent.click(asks.getByRole('button', { name: 'Save the limits' }));
  await part('What Clara may do').findByText('Act and report');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(told()).toEqual([{ permission: 'report' }]);
  screen.getByText("Saved. It counts from Clara's next step.");
});

test('a level that was only looked at stays as it was', async () => {
  await open(agents.working);
  pick('Change permission');
  const asks = dialog('What may Clara do alone?');
  fireEvent.click(asks.getByRole('radio', { name: 'Act It does the work and logs it.' }));
  await pass(600);
  fireEvent.click(asks.getByRole('button', { name: 'Keep it as it is' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(told()).toEqual([]);
  part('What Clara may do').getByText('Ask');
});

test('a level that was not saved says so in the dialog, and is not shown as saved', async () => {
  await open(agents.working);
  server.use(http.patch('*/api/v1/agents/:id', () => HttpResponse.error()));
  press('Change permission');
  const asks = dialog('What may Clara do alone?');
  fireEvent.click(asks.getByRole('radio', { name: 'Act It does the work and logs it.' }));
  fireEvent.click(asks.getByRole('button', { name: 'Save the limits' }));
  await asks.findByText('It was not saved');
  asks.getByText('Check your connection, then try again.');
  part('What Clara may do').getByText('Ask');
});

test('R2-Agent-PauseConfirm and R2-Agent-Paused: she is paused, and starts again', async () => {
  await open(agents.working);
  pick('Pause Clara');
  const asks = dialog('Pause Clara?');
  asks.getByText(
    'Clara finishes the step in progress and starts nothing new. What you already approved still happens.',
  );
  expect(told()).toEqual([]);
  await pass(600);
  fireEvent.click(asks.getByRole('button', { name: 'Pause Clara' }));
  await screen.findByText('Paused by you at 10:15');
  expect(told()).toEqual(['pause']);
  part('Now').getByText('Paused');
  // What cannot be done twice is not offered twice.
  press('More for Clara');
  expect(screen.queryByRole('menuitem', { name: 'Pause Clara' })).toBeNull();
  press('Start again');
  await part('Now').findByText('Working');
  expect(told()).toEqual(['pause', 'resume']);
  expect(screen.queryByText('Paused by you at 10:15')).toBeNull();
});

test('Keep Clara working pauses nobody', async () => {
  await open(agents.working);
  pick('Pause Clara');
  await pass(600);
  fireEvent.click(dialog('Pause Clara?').getByRole('button', { name: 'Keep Clara working' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(told()).toEqual([]);
});

test('a pause without an answer never looks like one that holds', async () => {
  await open(agents.working);
  server.use(http.post('*/api/v1/agents/:id/pause', () => HttpResponse.error()));
  pick('Pause Clara');
  await pass(600);
  fireEvent.click(dialog('Pause Clara?').getByRole('button', { name: 'Pause Clara' }));
  await screen.findByText('Clara may still be working');
  screen.getByText('Check your connection, then try again.');
  part('Now').getByText('Working');
  // It can be pressed again there, and the message goes when it holds.
  employing(fake, agents.working);
  await pass(600);
  press('Try again');
  await screen.findByText(/^Paused by you at/);
  expect(screen.queryByText('Clara may still be working')).toBeNull();
});

test('the message goes when she was paused all the same', async () => {
  await open(agents.working);
  server.use(http.post('*/api/v1/agents/:id/pause', () => HttpResponse.error()));
  pick('Pause Clara');
  await pass(600);
  fireEvent.click(dialog('Pause Clara?').getByRole('button', { name: 'Pause Clara' }));
  await screen.findByText('Clara may still be working');
  state.agent = agents.paused;
  FakeEvents.live[0]?.says('agent.state');
  await screen.findByText('Paused by you at 10:20');
  expect(screen.queryByText('Clara may still be working')).toBeNull();
});

test('a pause that did arrive is not called lost', async () => {
  await open(agents.working);
  server.use(
    http.post('*/api/v1/agents/:id/pause', () => {
      state.agent = agents.paused;
      return HttpResponse.error();
    }),
  );
  pick('Pause Clara');
  await pass(600);
  fireEvent.click(dialog('Pause Clara?').getByRole('button', { name: 'Pause Clara' }));
  await screen.findByText('Paused by you at 10:20');
  expect(screen.queryByText('Clara may still be working')).toBeNull();
});

test('a start that was lost says that she still stands', async () => {
  await open(agents.paused);
  server.use(http.post('*/api/v1/agents/:id/resume', () => HttpResponse.error()));
  press('Start again');
  await screen.findByText('Clara did not start again');
  screen.getByText('Paused by you at 10:20');
});

test('the page hears that she was paused somewhere else', async () => {
  await open(agents.working);
  state.agent = agents.paused;
  FakeEvents.live[0]?.says('agent.state');
  await screen.findByText('Paused by you at 10:20');
  state.agent = agents.waiting;
  FakeEvents.live[0]?.says('question.created');
  await screen.findByText('Raise the ad budget from €450 to €600?');
});

test('a team with the name of its business is named once', async () => {
  await open({ ...agents.working, team: 'Invoice check' });
  screen.getByText('Invoice check. Works since 2 October.');
});

test('since another year, and paused on another day', async () => {
  const pausedAt = '2026-12-24T10:20:00+02:00';
  await open({ ...agents.paused, since: '2025-10-02T09:00:00+03:00', about: null, pausedAt });
  screen.getByText('Marketing. Works since 2 October 2025.');
  screen.getByText('Paused by you yesterday at 10:20');
});

test('an agent that is not there opens Overview (F21)', async () => {
  const { location } = renderAt('/agent/gone');
  await vi.waitFor(() => {
    expect(location()).toBe('/overview');
  });
});
