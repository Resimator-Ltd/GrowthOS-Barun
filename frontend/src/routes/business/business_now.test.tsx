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

/** The answer arrives, and every Undo fails. */
const answering = (undo: () => Response) => {
  server.use(
    http.post('*/api/v1/questions/:id/answer', ({ params: { id } }) => {
      const answered = answers['ad-budget yes'];
      if (!answered) throw new Error('no answer');
      const open = inbox.open.filter((one) => one.id !== id);
      state.inbox = { ...inbox, open, answeredToday: [answered, ...inbox.answeredToday] };
      return HttpResponse.json(answered);
    }),
    http.post('*/api/v1/questions/:id/undo', undo),
  );
};
const pauseIt = async () => {
  press('Pause this business');
  await pass(600);
  fireEvent.click(screen.getByRole('button', { name: 'Pause it' }));
  await screen.findByText(/^Paused by you/);
};

test('an Undo that failed is said, also after the business was paused', async () => {
  answering(() => HttpResponse.error());
  await open();
  press('Raise to €600');
  await screen.findByText('Ad budget raised to €600.');
  press('Undo');
  await screen.findByText('Your answer was not taken back');
  await pauseIt();
  screen.getByText('Your answer was not taken back');
});

test('after a pause an answer can still be undone', async () => {
  answering(() => new HttpResponse(null, { status: 204 }));
  await open();
  press('Raise to €600');
  await screen.findByText('Ad budget raised to €600.');
  await pauseIt();
  screen.getByText('Ad budget raised to €600.');
  button('Undo');
});

test('an answer that was not saved is said, also after the business was paused', async () => {
  server.use(http.post('*/api/v1/questions/:id/answer', () => HttpResponse.error()));
  await open();
  press('Raise to €600');
  await screen.findByRole('button', { name: 'Send again' });
  await pauseIt();
  button('Send again');
});

test('an answer that was refused is said, although its question is gone', async () => {
  server.use(
    http.post('*/api/v1/questions/:id/answer', ({ params: { id } }) => {
      state.inbox = { ...inbox, open: inbox.open.filter((one) => one.id !== id) };
      return problem(409, 'question-expired', ['The time is over', 'Nothing was decided.']);
    }),
  );
  await open();
  press('Raise to €600');
  await screen.findByText(/The time is over/);
});

test('a pause that the server refused is not shown as one, and can be tried again', async () => {
  await open();
  server.use(http.post('*/api/v1/businesses/:id/pause', () => problem(500, 'server-error')));
  press('Pause this business');
  await pass(600);
  fireEvent.click(screen.getByRole('button', { name: 'Pause it' }));
  await screen.findByText('Invoice check may still be working');
  expect(screen.queryByText(/^Paused by you/)).toBeNull();
  // The keyboard goes on where it is said.
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'What needs you' }));
  button('Try again');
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
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'What needs you' }));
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
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'What needs you' }));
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

test.each([
  ['pause', invoiceCheck, paused, /^Paused by you/],
  ['resume', paused, invoiceCheck, 'Finance tech, fully running'],
] as const)(
  'a %s that arrived although its word was lost is shown as done',
  async (what, plan, after, says) => {
    const { has } = await open(plan);
    server.use(
      http.post(`*/api/v1/businesses/:id/${what}`, () => {
        has.plan = after;
        return HttpResponse.error();
      }),
    );
    if (what === 'pause') {
      press('Pause this business');
      await pass(600);
      fireEvent.click(screen.getByRole('button', { name: 'Pause it' }));
    } else press('Start again');
    await screen.findByText(says);
    await pass(600);
    expect(screen.queryByText(/may (still be working|be working again)$/)).toBeNull();
  },
);

test('a failure is no longer said once another window did it', async () => {
  const { has } = await open();
  server.use(http.post('*/api/v1/businesses/:id/pause', () => problem(500, 'server-error')));
  press('Pause this business');
  await pass(600);
  fireEvent.click(screen.getByRole('button', { name: 'Pause it' }));
  await screen.findByText('Invoice check may still be working');
  has.plan = paused;
  act(() => {
    FakeEvents.live[0]?.says('agent.state');
  });
  await screen.findByText(/^Paused by you/);
  expect(screen.queryByText('Invoice check may still be working')).toBeNull();
});

test('an Undo of another business that failed is not said here', async () => {
  const other = answers['price yes'] ?? inbox.answeredToday[0];
  if (!other) throw new Error('no answer');
  server.use(http.post('*/api/v1/questions/:id/undo', () => HttpResponse.error()));
  state.inbox = { ...inbox, answeredToday: [other] };
  const { follow } = await open();
  follow('/inbox');
  const [undo] = await screen.findAllByRole('button', { name: /^Undo/ });
  if (!undo) throw new Error('no undo');
  // Nobody presses anything in the first moment.
  await pass(1_200);
  fireEvent.click(undo);
  await screen.findByText('Your answer was not taken back');
  follow('/business/invoice-check');
  await screen.findByRole('region', { name: 'Team' });
  await pass(600);
  expect(screen.queryByText('Your answer was not taken back')).toBeNull();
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

const askLead = (text: string) => {
  fireEvent.change(screen.getByRole('textbox', { name: 'Your question' }), {
    target: { value: text },
  });
  send();
};

test('questions that were not sent stay, also after a look at another tab', async () => {
  server.use(http.post('*/api/v1/ask', () => HttpResponse.error()));
  const { location } = await open();
  askLead('Is the fix ready?');
  await screen.findByText('Your question may not be sent');
  askLead('Which ads work best?');
  await screen.findByText('Which ads work best?');
  press('Plan and results');
  await screen.findByRole('region', { name: 'Development' });
  press('Now');
  await screen.findByText('Is the fix ready?');
  screen.getByText('Which ads work best?');
  expect(location()).toBe('/business/invoice-check');
  const [again] = screen.getAllByRole('button', { name: 'Try again' });
  if (!again) throw new Error('no button');
  again.focus();
  fireEvent.click(again);
  // The button is gone, and the keyboard is at the field.
  expect(document.activeElement).toBe(screen.getByRole('textbox', { name: 'Your question' }));
  await vi.waitFor(() => {
    expect(screen.getAllByText('Your question may not be sent')).toHaveLength(2);
  });
});

test('an answer that comes while another tab is open leaves the owner there', async () => {
  const gate = new EventTarget();
  const slow = new Promise((done) => {
    gate.addEventListener('open', done);
  });
  server.use(
    http.post('*/api/v1/ask', async () => {
      await slow;
      const talk = { id: 'talk', to: 'maya', state: 'looking', lines: [], sources: [], task: null };
      return HttpResponse.json(talk);
    }),
  );
  const { location } = await open();
  askLead('Is the fix ready?');
  press('Plan and results');
  await screen.findByRole('region', { name: 'Development' });
  gate.dispatchEvent(new Event('open'));
  await pass(600);
  expect(location()).toBe('/business/invoice-check');
});

test('a question that fails while another tab is open is not lost', async () => {
  const gate = new EventTarget();
  const failing = new Promise((done) => {
    gate.addEventListener('open', done);
  });
  server.use(
    http.post('*/api/v1/ask', async () => {
      await failing;
      return HttpResponse.error();
    }),
  );
  await open();
  askLead('Is the fix ready?');
  press('Plan and results');
  await screen.findByRole('region', { name: 'Development' });
  gate.dispatchEvent(new Event('open'));
  await pass(600);
  press('Now');
  await screen.findByText('Is the fix ready?');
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
  undo.focus();
  fireEvent.click(undo);
  await vi.waitFor(() => {
    expect(screen.queryByText(/^New focus/)).toBeNull();
  });
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'What needs you' }));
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

test('a focus that was not set stays, also after a look at another tab', async () => {
  await open();
  server.use(http.put('*/api/v1/businesses/:id/focus', () => HttpResponse.error()));
  await write(CAFES);
  await screen.findByText(/^The focus (was not|may not be) set$/);
  press('Plan and results');
  await screen.findByRole('region', { name: 'Development' });
  press('Now');
  await screen.findByText(CAFES);
  server.resetHandlers();
  running(fake, invoiceCheck);
  press('Try again');
  await screen.findByText(/^New focus/);
  // The button is gone, and the keyboard is at the field.
  expect(document.activeElement).toBe(screen.getByRole('textbox'));
});

test('words that come while an undo is under way are not lost', async () => {
  await open();
  await write(CAFES);
  await screen.findByText(/^New focus/);
  const gate = new EventTarget();
  const slow = new Promise((done) => {
    gate.addEventListener('open', done);
  });
  server.use(
    http.post('*/api/v1/businesses/:id/focus/undo', async () => {
      await slow;
      return HttpResponse.json(invoiceCheck);
    }),
  );
  fireEvent.change(screen.getByRole('textbox'), { target: { value: 'Fix the import first.' } });
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('no undo');
  fireEvent.click(undo);
  send();
  await screen.findByText('The focus was not set');
  screen.getByText('Fix the import first.');
  gate.dispatchEvent(new Event('open'));
  await pass(600);
  press('Try again');
  await screen.findByText(
    'New focus: Fix the import first. Each agent reads it with its next step.',
  );
});

test('a focus whose word was lost is shown as set once the page knows', async () => {
  const { has } = await open();
  server.use(
    http.put('*/api/v1/businesses/:id/focus', () => HttpResponse.error()),
    http.get('*/api/v1/businesses/:id/plan', () => HttpResponse.error()),
  );
  await write(CAFES);
  await screen.findByText('The focus may not be set');
  const focus = { id: 'new', text: CAFES, undoUntil: '2026-12-25T10:25:00+02:00' };
  server.resetHandlers();
  has.plan = running(fake, { ...invoiceCheck, now: { ...invoiceCheck.now, focus } }).plan;
  act(() => {
    FakeEvents.live[0]?.says('agent.state');
  });
  await screen.findByText(/^New focus/);
  expect(screen.queryByText('The focus may not be set')).toBeNull();
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('no undo');
  fireEvent.click(undo);
  await vi.waitFor(() => {
    expect(screen.queryByText(/^New focus/)).toBeNull();
  });
  await pass(600);
  expect(screen.queryByText('The focus may not be set')).toBeNull();
});

test('a focus and an undo that arrived although their word was lost are shown as done', async () => {
  const { has } = await open();
  const focus = { id: 'new', text: CAFES, undoUntil: '2026-12-25T10:25:00+02:00' };
  server.use(
    http.put('*/api/v1/businesses/:id/focus', () => {
      has.plan = { ...has.plan, now: { ...has.plan.now, focus } };
      return HttpResponse.error();
    }),
    http.post('*/api/v1/businesses/:id/focus/undo', () => {
      has.plan = invoiceCheck;
      return HttpResponse.error();
    }),
  );
  await write(CAFES);
  await screen.findByText('Focus set for Invoice check.');
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('no undo');
  fireEvent.click(undo);
  await vi.waitFor(() => {
    expect(screen.queryByText(/^New focus/)).toBeNull();
  });
  await pass(600);
  expect(screen.queryByText(/still count/)).toBeNull();
});

test('without an answer to the undo nobody knows whether the focus still counts', async () => {
  await open();
  await write(CAFES);
  await screen.findByText(/^New focus/);
  server.use(
    http.post('*/api/v1/businesses/:id/focus/undo', () => HttpResponse.error()),
    http.get('*/api/v1/businesses/:id/plan', () => HttpResponse.error()),
  );
  const [undo] = screen.getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('no undo');
  fireEvent.click(undo);
  await screen.findByText('The focus may still count');
});

test('the field takes 500 letters for a focus and 2,000 for a question', async () => {
  await open();
  expect(screen.getByRole<HTMLInputElement>('textbox').maxLength).toBe(2_000);
  press('Set the focus');
  await screen.findByRole('textbox', { name: 'The focus' });
  expect(screen.getByRole<HTMLInputElement>('textbox').maxLength).toBe(500);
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
