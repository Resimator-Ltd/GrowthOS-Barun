import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { OneAgent } from '../../api/agents';
import { agents, at1015, employing } from '../../testing/agents';
import { FakeEvents } from '../../testing/events';
import { renderAt } from '../../testing/render';
import { fakeServer } from '../../testing/server';
import { tasks } from '../../testing/tasks';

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
    'Models',
    'What Clara learned',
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
  may.getByText(
    'Money, publishing, messages to real people and live trades wait for you, except money moves you allowed in a rule.',
  );
  part('Works with').getByText('Checks the work');
  // What needs a model, a call or another phase is not there.
  for (const name of ['Ask Clara', 'Call', 'What she learned', 'Performance']) {
    expect(screen.queryByText(name)).toBeNull();
  }
  fake.state.task = { ...tasks.running, id: 'headline' };
  fireEvent.click(part('Now').getByRole('link', { name: 'Open the task' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/task/headline');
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
  part('Now').getByText('Test a new headline on search ads');
});

test('what the agent learned stands there, and leads to Memory', async () => {
  const { location } = await open(agents.working);
  const learned = part('What Clara learned');
  learned.getByText('From 30 days of social ads with no customers.');
  fireEvent.click(learned.getByRole('button', { name: /^Bookkeepers search/ }));
  await vi.waitFor(() => {
    expect(location()).toBe('/memory');
  });
});

test('without a lesson nothing is said about learning', async () => {
  await open({ ...agents.working, learned: [] });
  expect(screen.queryByRole('heading', { name: 'What Clara learned' })).toBeNull();
});

test('whoever does not pause goes on at the menu', async () => {
  await open(agents.working);
  press('More for Clara');
  fireEvent.click(await screen.findByRole('menuitem', { name: 'Pause Clara' }));
  await pass(600);
  fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: /^Keep/ }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'More for Clara' }));
});

test('an agent with nothing to do says so', async () => {
  await open({ ...agents.working, state: 'idle', task: null, tasks: [], checker: null });
  part('Now').getByText('Nothing to do right now');
  part('Latest tasks').getByText('No tasks yet.');
  expect(screen.queryByRole('heading', { name: 'Works with' })).toBeNull();
});

test('who waits for an answer and has no task is not said to have nothing to do', async () => {
  await open({ ...agents.waiting, task: null });
  part('Now').getByText('Waits for you');
  expect(screen.queryByText('Nothing to do right now')).toBeNull();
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
    'Money, publishing, messages to real people and live trades wait for you at every level, except money moves you allowed in a rule.',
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
  const pausedSince = state.agent?.pausedAt;
  expect(told()).toEqual(['pause']);
  part('Now').getByText('Paused');
  // What cannot be done twice is not offered twice.
  press('More for Clara');
  expect(screen.queryByRole('menuitem', { name: 'Pause Clara' })).toBeNull();
  press('Start again');
  await part('Now').findByText('Working');
  expect(told()).toEqual(['pause', { pausedAt: pausedSince }]);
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

test('a start that was lost says that nobody knows', async () => {
  await open(agents.paused);
  // It arrived, and nothing came back since.
  server.use(
    http.post('*/api/v1/agents/:id/resume', () => HttpResponse.error()),
    http.get('*/api/v1/agents/:id', () => HttpResponse.error()),
  );
  press('Start again');
  await screen.findByText('Clara may be working again');
  expect(screen.queryByText('Clara did not start again')).toBeNull();
});

test('a start ends only the pause that the page showed', async () => {
  await open(agents.paused);
  state.agent = { ...agents.paused, pausedAt: '2026-12-25T10:30:00+02:00' };
  press('Start again');
  await screen.findByText('Clara did not start again');
  screen.getByText('There is a newer pause. Look at it again.');
  screen.getByText('Paused by you at 10:30');
});

test('an answer that comes late does not hide what happened since', async () => {
  await open(agents.working);
  let answer: () => void = () => undefined;
  server.use(
    http.post('*/api/v1/agents/:id/pause', async () => {
      await new Promise<void>((done) => (answer = done));
      return HttpResponse.json(agents.paused);
    }),
  );
  pick('Pause Clara');
  await pass(600);
  fireEvent.click(dialog('Pause Clara?').getByRole('button', { name: 'Pause Clara' }));
  await pass(300);
  // She was paused, and started again on another page. The first answer comes after that.
  answer();
  await pass(300);
  expect(screen.queryByRole('dialog')).toBeNull();
  part('Now').getByText('Working');
  expect(screen.queryByText(/^Paused by you/)).toBeNull();
});

test('a level is saved also when the page shows it already, because the page can be old', async () => {
  await open(agents.working);
  state.agent = { ...agents.working, permission: 'act' };
  press('Change permission');
  await pass(600);
  fireEvent.click(
    dialog('What may Clara do alone?').getByRole('button', { name: 'Save the limits' }),
  );
  await screen.findByText("Saved. It counts from Clara's next step.");
  expect(told()).toEqual([{ permission: 'ask' }]);
  expect(state.agent.permission).toBe('ask');
});

/** Nothing comes back any more, whatever was asked. */
const goOffline = () => {
  server.use(
    http.all('*/api/v1/agents/:id', () => HttpResponse.error()),
    http.all('*/api/v1/agents/:id/:what', () => HttpResponse.error()),
  );
};

test.each(['Ask', 'Act and report'])(
  'without any answer the page does not know whether %s was saved, and says so',
  async (level) => {
    await open(agents.working);
    goOffline();
    press('Change permission');
    const asks = dialog('What may Clara do alone?');
    fireEvent.click(asks.getByRole('radio', { name: new RegExp(`^${level} It`) }));
    await pass(600);
    fireEvent.click(asks.getByRole('button', { name: 'Save the limits' }));
    await asks.findByText('It may not be saved');
    expect(screen.queryByText(/^Saved\./)).toBeNull();
    expect(screen.queryByText('It was not saved')).toBeNull();
  },
);

test('whoever opens the menu by keyboard stands on its first item', async () => {
  await open(agents.working);
  const more = screen.getByRole('button', { name: 'More for Clara' });
  more.focus();
  fireEvent.click(more);
  await vi.waitFor(() => {
    expect(document.activeElement).toBe(
      screen.getByRole('menuitem', { name: 'Change permission' }),
    );
  });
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
  await open({ ...agents.paused, since: '2025-10-02T09:00:00+03:00', business: null, pausedAt });
  screen.getByText('Marketing. Works since 2 October 2025.');
  screen.getByText('Paused by you yesterday at 10:20');
});

test.each([
  ['loads', () => delay('infinite')],
  ['did not load', () => HttpResponse.error()],
])('there is a way back while the page %s', async (_, answer) => {
  server.use(http.get('*/api/v1/agents/:id', answer));
  const { location } = renderAt('/agent/clara');
  await pass(4_000);
  fireEvent.click(await screen.findByRole('button', { name: 'Company chart' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/agents');
  });
});

test('an agent of a paused business says so, and the business starts it again', async () => {
  const { location } = await open({
    ...agents.waiting,
    state: 'paused',
    businessPaused: true,
  });
  // Its question waits in the inbox.
  expect(screen.queryByRole('button', { name: 'Open the question' })).toBeNull();
  screen.getByText('Invoice check is paused');
  screen.getByText('Clara starts nothing new. What you already approved still happens.');
  expect(screen.queryByRole('button', { name: 'Start again' })).toBeNull();
  press('Open Invoice check');
  await vi.waitFor(() => {
    expect(location()).toBe('/business/invoice-check');
  });
});

test('R-09: a task that stands still is not called running', async () => {
  const [first, ...others] = agents.working.tasks;
  if (!first) throw new Error('no task');
  await open({ ...agents.working, tasks: [{ ...first, state: 'still' }, ...others] });
  part('Latest tasks').getByText(/^Stopped or paused, started /);
  expect(part('Latest tasks').queryByText(/^Running since/)).toBeNull();
});

test('Back leads to the business', async () => {
  const { location } = await open(agents.working);
  fireEvent.click(screen.getByRole('button', { name: 'Invoice check' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/business/invoice-check');
  });
});

test('Back from an agent of no single business leads to the chart', async () => {
  const { location } = await open({ ...agents.working, business: null });
  fireEvent.click(screen.getByRole('button', { name: 'Company chart' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/agents');
  });
});

test('an agent that is not there opens Overview (F21)', async () => {
  const { location } = renderAt('/agent/gone');
  await vi.waitFor(() => {
    expect(location()).toBe('/overview');
  });
});
