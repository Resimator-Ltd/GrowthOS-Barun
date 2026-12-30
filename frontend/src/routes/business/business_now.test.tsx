import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { BusinessPlan } from '../../api/business';
import { invoiceCheck, pausedAt, routeDay, running } from '../../testing/business';
import { FakeEvents } from '../../testing/events';
import { answers, inbox } from '../../testing/inbox';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:15:00+02:00'), shouldAdvanceTime: true });
  state.inbox = inbox;
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const button = (name: string | RegExp) =>
  within(screen.getByRole('main')).getByRole('button', { name });
const press = (name: string | RegExp) => {
  const pressed = button(name);
  pressed.focus();
  fireEvent.click(pressed);
};
const main = () => screen.getByRole('main').textContent;
const part = (name: string) => within(screen.getByRole('region', { name }));
const team = () =>
  part('Team')
    .getAllByRole('button')
    .map((one) => one.textContent);
const paused = pausedAt(invoiceCheck, '2026-12-25T10:20:00+02:00');

/** The tab and the button have one name. */
const send = () => {
  const form = screen.getByRole('textbox').closest('form');
  if (!form) throw new Error('no form');
  fireEvent.submit(form);
};

async function open(plan: BusinessPlan = invoiceCheck, more = '') {
  const has = running(fake, plan);
  const page = renderAt(`/business/${plan.id}${more}`);
  await screen.findByRole('region', { name: 'Team' });
  await pass(600);
  return { ...page, has };
}

test('R2-Biz-Now: what it does, who does what, and what waits for you', async () => {
  await open();
  screen.getByRole('heading', { level: 1, name: 'Invoice check' });
  screen.getByText('Finance tech, fully running');
  screen.getByText('Finds mistakes in supplier invoices.');
  screen.getByText('Last decision');
  screen.getByText('A shared login by Friday.');
  expect(part('Team').getByText('agents').previousSibling?.textContent).toBe('5');
  part('Team').getByText('3 at a task, 1 waits for you, 1 free.');
  expect(team()).toEqual([
    'MMaya (Manager)Plan next week',
    'EErik (Developer)Fix the PDF import',
    'CClara (Ads manager)Waits for you',
    'MMartin (Outreach)Write to 12 bookkeepers',
    'SSofia (Support)Nothing to do right now',
  ]);
  const waits = part('Waiting for you');
  waits.getByText('Raise the ad budget from €450 to €600?');
  waits.getByRole('button', { name: 'Raise to €600' });
  waits.getByRole('button', { name: 'Keep €450' });
  // Another business asks something too, and that is not said here.
  expect(main()).not.toContain('Ask buyers for €190 a month?');
  // Money, the index, calls and what agents say to each other wait for their steps.
  expect(main()).not.toMatch(/a month|Customers|index|Performance|Call|Talking/);
});

test('a business opens on "Now", also with an unknown tab', async () => {
  const { steps } = await open(invoiceCheck, '?tab=weather');
  press('Plan and results');
  await screen.findByRole('region', { name: 'Development' });
  expect(steps().address).toBe('/business/invoice-check?tab=plan');
  press('Now');
  await screen.findByRole('region', { name: 'Team' });
  expect(steps().address).toBe('/business/invoice-check');
});

test('an agent opens its page', async () => {
  const { location } = await open();
  press(/^M?Maya/);
  await vi.waitFor(() => {
    expect(location()).toBe('/agent/maya');
  });
});

test('nobody works here, nothing was written and nothing waits', async () => {
  running(fake, routeDay);
  renderAt('/business/route-day');
  await screen.findByRole('region', { name: 'Team' });
  part('Team').getByText('Nobody works here yet.');
  part('Waiting for you').getByText('Nothing waits for you here.');
  expect(screen.queryByText('Last decision')).toBeNull();
  // There is nobody to ask.
  expect(screen.queryByRole('textbox')).toBeNull();
});

test('the question is answered here, and can be undone', async () => {
  server.use(
    http.post('*/api/v1/questions/:id/answer', async ({ params: { id }, request }) => {
      state.asked.push({ path: `answer ${String(id)}`, body: await request.json() });
      const answered = answers['ad-budget yes'];
      if (!answered) throw new Error('no answer');
      state.inbox = {
        ...inbox,
        open: inbox.open.filter((one) => one.id !== id),
        answeredToday: [answered, ...inbox.answeredToday],
      };
      return HttpResponse.json(answered);
    }),
    http.post('*/api/v1/questions/:id/undo', ({ params: { id } }) => {
      state.asked.push({ path: `undo ${String(id)}`, body: null });
      state.inbox = inbox;
      return new HttpResponse(null, { status: 204 });
    }),
  );
  await open();
  press('Raise to €600');
  await screen.findByText('Ad budget raised to €600.');
  await part('Waiting for you').findByText('Nothing waits for you here.');
  press('Undo');
  await part('Waiting for you').findByText('Raise the ad budget from €450 to €600?');
  expect(state.asked.map(({ path }) => path)).toEqual(['answer ad-budget', 'undo ad-budget']);
});

test('R2-Biz-PauseConfirm: it says what stops and what does not, and nothing happens before the yes', async () => {
  await open();
  press('Pause this business');
  const asks = within(screen.getByRole('dialog', { name: 'Pause Invoice check?' }));
  asks.getByText(
    'All 5 agents finish the step in progress and start nothing new. Nothing is deleted.',
  );
  asks.getByText('What you already approved');
  asks.getByText('New steps and new tasks, also of shared teams');
  asks.getByText('Any time, from this page');
  await pass(600);
  fireEvent.click(asks.getByRole('button', { name: 'Keep it running' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(button('Pause this business'));
  expect(state.asked).toEqual([]);
});

test('R2-Biz-Paused: nobody is called working, and it can start again (R-09)', async () => {
  await open();
  press('Pause this business');
  await pass(600);
  fireEvent.click(screen.getByRole('button', { name: 'Pause it' }));
  await screen.findByText('Paused by you at 10:15');
  screen.getByText('Agents start nothing new. What you already approved still happens.');
  screen.getByText('Finance tech, paused');
  part('Team').getByText('Paused. Nobody starts anything new.');
  expect(team()[1]).toBe('EErik (Developer)Paused. Fix the PDF import');
  // It waits until the business goes on, as on the page of an agent.
  expect(screen.queryByRole('button', { name: 'Raise to €600' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Pause this business' })).toBeNull();
  await pass(600);
  press('Start again');
  await screen.findByText('Finance tech, fully running');
  expect(screen.queryByText(/^Paused by you/)).toBeNull();
  button('Raise to €600');
  // The pause that the page showed, and no other.
  const began: unknown = expect.stringMatching(/^2026-12-25T08:15:/);
  expect(state.asked).toEqual([
    { path: 'pause invoice-check', body: null },
    { path: 'resume invoice-check', body: { pausedAt: began } },
  ]);
});

test('while somebody still finishes a step, the pause says so', async () => {
  await open({ ...paused, working: 1 });
  part('Team').getByText('Paused. 1 agent still finishes a step.');
  screen.getByText('Finance tech, paused');
});

test('paused on another day says which', async () => {
  await open(pausedAt(invoiceCheck, '2026-12-24T18:00:00+02:00'));
  screen.getByText('Paused by you yesterday at 18:00');
});

test.each([
  ['pause', invoiceCheck, 'Invoice check may still be working'],
  ['resume', paused, 'Invoice check may be working again'],
])('without an answer to %s the page says that nobody knows', async (what, plan, title) => {
  await open(plan);
  server.use(http.all('*/api/v1/businesses/:id/:what', () => HttpResponse.error()));
  if (what === 'pause') {
    press('Pause this business');
    await pass(600);
    fireEvent.click(screen.getByRole('button', { name: 'Pause it' }));
  } else press('Start again');
  await screen.findByText(title);
});

test('a newer pause of another window is not ended', async () => {
  await open(paused);
  server.use(
    http.post('*/api/v1/businesses/:id/resume', () =>
      problem(409, 'paused-again', ['There is a newer pause', 'Look at it again, then decide.']),
    ),
  );
  press('Start again');
  await screen.findByText('Invoice check did not start again');
  screen.getByText(/There is a newer pause/);
  button('Start again');
});

test('asking goes to whoever leads the business', async () => {
  server.use(
    http.post('*/api/v1/ask', async ({ request }) => {
      state.asked.push({ path: 'ask', body: await request.json() });
      return HttpResponse.json({
        id: 'talk',
        to: 'maya',
        state: 'looking',
        lines: [],
        sources: [],
        task: null,
      });
    }),
  );
  const { location } = await open();
  fireEvent.change(screen.getByRole('textbox', { name: 'Your question' }), {
    target: { value: 'Is the fix ready?' },
  });
  send();
  await vi.waitFor(() => {
    expect(location()).toBe('/ask');
  });
  expect(state.asked).toEqual([
    { path: 'ask', body: { text: 'Is the fix ready?', to: 'maya', after: null } },
  ]);
});

test('a question that was not sent stays, and can be sent again', async () => {
  server.use(http.post('*/api/v1/ask', () => HttpResponse.error()));
  const { location } = await open();
  fireEvent.change(screen.getByRole('textbox', { name: 'Your question' }), {
    target: { value: 'Is the fix ready?' },
  });
  send();
  await screen.findByText('Your question may not be sent');
  screen.getByText('Is the fix ready?');
  button('Try again');
  expect(location()).toBe('/business/invoice-check');
});

const CAFES = 'Win the café chain before Monday';
const write = async (text: string) => {
  press('Set the focus');
  const field = await screen.findByRole('textbox', { name: 'The focus' });
  fireEvent.change(field, { target: { value: text } });
  press('Set');
};

test('R2-Biz-Focus and R2-Biz-FocusSet: a focus is set, stands there, and can be taken back', async () => {
  await open();
  await write(CAFES);
  await screen.findByText('Focus set for Invoice check.');
  screen.getByText(`New focus: ${CAFES}. Each agent reads it with its next step.`);
  expect(screen.getByText('Focus').nextSibling?.textContent).toBe(CAFES);
  // What waits for the owner still waits.
  button('Raise to €600');
  // No agent writes plans yet, so nobody says that the plan changed.
  expect(main()).not.toMatch(/changed today/);
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('no undo');
  fireEvent.click(undo);
  await vi.waitFor(() => {
    expect(screen.queryByText(/^New focus/)).toBeNull();
  });
  expect(screen.queryByText('Focus set for Invoice check.')).toBeNull();
  expect(screen.queryByText('Focus')).toBeNull();
  expect(state.asked).toEqual([
    { path: 'focus invoice-check', body: { text: CAFES } },
    { path: 'undo focus invoice-check', body: { focus: CAFES } },
  ]);
});

test('a focus that another window replaced is not called set any more', async () => {
  const { has } = await open();
  await write(CAFES);
  await screen.findByText('Focus set for Invoice check.');
  const { focus } = has.plan.now;
  if (!focus) throw new Error('no focus');
  const newer = { ...focus, id: 'newer', text: 'Fix the import first.' };
  has.plan = { ...has.plan, now: { ...has.plan.now, focus: newer } };
  act(() => {
    FakeEvents.live[0]?.says('agent.state');
  });
  await screen.findByText(
    'New focus: Fix the import first. Each agent reads it with its next step.',
  );
  expect(screen.queryByText('Focus set for Invoice check.')).toBeNull();
});

test('R-08: after ten minutes the focus stays, without Undo', async () => {
  await open();
  await write(CAFES);
  await screen.findByText(/^New focus/);
  await pass(11 * 60_000);
  expect(screen.queryByText(/^New focus/)).toBeNull();
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  expect(screen.getByText('Focus').nextSibling?.textContent).toBe(CAFES);
});

test.each([
  ['The focus was not set', () => problem(400, 'unreadable-request'), false],
  ['The focus may not be set', () => HttpResponse.error(), true],
])('"%s", and the words are not lost', async (title, answer, isAway) => {
  await open();
  server.use(http.put('*/api/v1/businesses/:id/focus', answer));
  if (isAway) server.use(http.get('*/api/v1/businesses/:id/plan', answer));
  await write(CAFES);
  const notice = (await screen.findByText(title)).closest('.go-banner');
  if (!(notice instanceof HTMLElement)) throw new Error('no notice');
  within(notice).getByText(CAFES);
  expect(screen.queryByText(/^New focus/)).toBeNull();
  server.resetHandlers();
  running(fake, invoiceCheck);
  fireEvent.click(within(notice).getByRole('button', { name: 'Try again' }));
  await screen.findByText(/^New focus/);
  expect(screen.queryByText(title)).toBeNull();
});

test('an undo that came too late says that the focus still counts', async () => {
  await open();
  await write(CAFES);
  await screen.findByText(/^New focus/);
  server.use(
    http.post('*/api/v1/businesses/:id/focus/undo', () =>
      problem(409, 'undo-over', ['This can no longer be undone', 'Set another focus instead.']),
    ),
  );
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('no undo');
  fireEvent.click(undo);
  await screen.findByText('The focus still counts');
  screen.getByText(/Set another focus instead\./);
});

test('it changes without a reload', async () => {
  const { has } = await open();
  has.plan = paused;
  act(() => {
    FakeEvents.live[0]?.says('agent.state');
  });
  await screen.findByText('Paused by you at 10:20');
});

test('while it loads the tabs stand there', async () => {
  server.use(http.get('*/api/v1/businesses/:id/plan', () => delay('infinite')));
  renderAt('/business/invoice-check');
  await pass(2_000);
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  button('Plan and results');
  expect(screen.queryByText('Not built yet')).toBeNull();
});

test('R-17: an old page says how old it is, and the inbox counts too', async () => {
  await open();
  server.use(http.get('*/api/v1/questions', () => HttpResponse.error()));
  await pass(61_000);
  await screen.findByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
});

test('when only the questions did not come, the page says so', async () => {
  server.use(http.get('*/api/v1/questions', () => HttpResponse.error()));
  await open();
  await screen.findByText('Connection lost');
  expect(screen.queryByText('Nothing waits for you here.')).toBeNull();
});
