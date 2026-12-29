import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { BusinessPlan, PlannedTask } from '../../api/business';
import { invoiceCheck, routeDay, running } from '../../testing/business';
import { FakeEvents } from '../../testing/events';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:00:00+02:00'), shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const team = (name: string) => within(screen.getByRole('region', { name }));
const dialog = (name: string) => within(screen.getByRole('dialog', { name }));
const fill = (name: string, value: string) => {
  fireEvent.change(within(screen.getByRole('dialog')).getByRole('textbox', { name }), {
    target: { value },
  });
};

/** Opens the question about the goal, as a browser does, with the keyboard on the button. */
const askForGoal = async (name = 'Change the goal') => {
  const button = screen.getByRole('button', { name });
  button.focus();
  fireEvent.click(button);
  await pass(600);
};

async function open(plan: BusinessPlan = invoiceCheck, more = '') {
  const has = running(fake, plan);
  const page = renderAt(`/business/${plan.id}${more}`);
  await screen.findByRole('heading', { level: 1, name: plan.name });
  await pass(600);
  return { ...page, has };
}

/** One task of Erik in this state. */
const withTask = (state: PlannedTask['state']): BusinessPlan => ({
  ...invoiceCheck,
  teams: invoiceCheck.teams.map((one) => ({
    ...one,
    plan: one.plan.slice(0, 1).map((task) => ({ ...task, state })),
  })),
});

test('R2-Biz-Plan: each team with its goal, its work, and what went well and wrong', async () => {
  const { location } = await open();
  screen.getByText('Finance tech, fully running');
  screen.getByText('Good, selling');
  screen.getByText('6 of 7');
  const development = team('Development');
  development.getByText('Import works for 9 of 10 PDF types');
  development.getByText('8 of 9');
  development.getByText('From GitHub, 09:00.');
  development.getByText('Erik, doing now');
  development.getByText('Erik, next');
  development.getByText('The first fix broke Swedish invoices.');
  development.getByText('Learned: test with one invoice from each country first.');
  // What went wrong has the same room, also when it is nothing.
  const sales = team('Outreach and sales');
  sales.getByText('Martin, done');
  expect(sales.getAllByText('Nothing so far.')).toHaveLength(2);
  const week = team('This week');
  week.getByText('Tasks with proof');
  week.getByText('61');
  week.getByText('Sent back by you');
  week.getByText('1');
  const goal = team('Team goal');
  goal.getByText('14 of 20');
  goal.getByText('From Stripe, 09:50.');
  fireEvent.click(
    development.getByRole('link', { name: 'Fix the PDF import for scanned invoices' }),
  );
  expect(location()).toBe('/task/pdf');
});

test('R-15: what went well leads to the work that proves it', async () => {
  const { location } = await open();
  fireEvent.click(screen.getByRole('link', { name: 'Import time fell from 14 to 6 seconds.' }));
  expect(location()).toBe('/task/faster');
});

test('R-17: a goal that nothing measured shows no figure', async () => {
  await open();
  const sales = team('Outreach and sales');
  sales.getByText('Talks with buyers this week');
  sales.getByText('Target 8. Nothing has measured it yet.');
  expect(sales.queryByText(/of 8/)).toBeNull();
});

test.each([
  ['waiting', 'Erik, waits for you'],
  ['sent-back', 'Erik, sent back'],
  ['still', 'Erik, stopped or paused'],
  ['failed', 'Erik, failed'],
] as const)('work that is %s says so', async (state, text) => {
  await open(withTask(state));
  team('Development').getByText(text);
  expect(team('Development').queryByText(/doing now|next/)).toBeNull();
});

test('R-09: a business in which everybody stands still is not called running', async () => {
  await open({ ...invoiceCheck, working: 0 });
  screen.getByText('Finance tech, stopped or paused');
  expect(screen.queryByText(/fully running/)).toBeNull();
});

test('R2-Biz-NoPlan: it says so, and a goal can be set all the same', async () => {
  await open(routeDay);
  screen.getByText('In production, validating');
  screen.getByText('Act, validating');
  screen.getByText('2 of 7');
  screen.getByText('No plan for today yet');
  screen.getByText('The work of an agent stands here as soon as it has a task.');
  screen.getByText('No goal yet.');
  screen.getByRole('button', { name: 'Set a goal' });
});

test('a business that nobody measured has no health, and one without an industry says how far it is', async () => {
  await open({ ...invoiceCheck, health: null, industry: null });
  expect(screen.queryByText(/^Good/)).toBeNull();
  screen.getByText('Fully running');
});

test('R2-Biz-Plan-Loading: the tabs and the rows are on their way', async () => {
  server.use(http.get('*/api/v1/businesses/:id/plan', () => delay('infinite')));
  renderAt('/business/invoice-check');
  await pass(600);
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  screen.getByRole('button', { name: 'Plan and results' });
});

test.each(['Now', 'Product', 'Growth', 'Operations', 'Finance'])(
  'F5: "%s" is not built yet, and the tabs keep their place',
  async (tab) => {
    const { steps } = await open();
    press(tab);
    await screen.findByText('Not built yet');
    expect(screen.queryByRole('region', { name: 'Development' })).toBeNull();
    screen.getByRole('heading', { level: 1, name: 'Invoice check' });
    expect(steps().address).toContain('?tab=');
    press('Plan and results');
    await screen.findByRole('region', { name: 'Development' });
    expect(steps().address).toBe('/business/invoice-check');
  },
);

test('a link opens the tab that it names', async () => {
  await open(invoiceCheck, '?tab=finance');
  screen.getByText('Not built yet');
});

test('a link to an unknown tab opens the plan', async () => {
  await open(invoiceCheck, '?tab=weather');
  screen.getByRole('region', { name: 'Development' });
});

test('R2-Biz-Goal: the goal is changed, and the figure stays while the same is counted', async () => {
  await open();
  await askForGoal();
  const asks = dialog('Change the team goal');
  expect(asks.getByRole<HTMLInputElement>('textbox', { name: 'Goal' }).value).toBe(
    'Paying customers by 31 January',
  );
  asks.getByText('Now 14.');
  fill('Target', '25');
  fireEvent.click(asks.getByRole('button', { name: 'Save the goal' }));
  await screen.findByText('The goal is saved.');
  expect(state.asked).toEqual([
    { path: 'goal invoice-check', body: { text: 'Paying customers by 31 January', target: 25 } },
  ]);
  team('Team goal').getByText('14 of 25');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Change the goal' }));
});

test('a first goal has no figure, and the button changes its name', async () => {
  await open(routeDay);
  await askForGoal('Set a goal');
  const asks = dialog('Set the team goal');
  expect(asks.queryByText(/^Now/)).toBeNull();
  fill('Goal', 'Talks with 20 drivers');
  fill('Target', '20');
  fireEvent.click(asks.getByRole('button', { name: 'Save the goal' }));
  await screen.findByText('The goal is saved.');
  team('Team goal').getByText('Target 20. Nothing has measured it yet.');
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Change the goal' }));
});

test.each([
  ['', '20', 'Say what the team should reach.'],
  ['Customers', '', 'Write a whole number above 0.'],
  ['Customers', '0', 'Write a whole number above 0.'],
  ['Customers', '-3', 'Write a whole number above 0.'],
  ['Customers', '2.5', 'Write a whole number above 0.'],
  ['Customers', '1e3', 'Write a whole number above 0.'],
  ['Customers', '1000000001', 'Use at most 1,000,000,000.'],
])('the goal "%s" with the target "%s" is not sent', async (text, target, wrong) => {
  await open();
  await askForGoal();
  fill('Goal', text);
  fill('Target', target);
  press('Save the goal');
  await screen.findByText(wrong);
  expect(state.asked).toEqual([]);
});

test('spaces and separators in a target are read as a person means them', async () => {
  await open();
  await askForGoal();
  fill('Target', ' 12,500 ');
  press('Save the goal');
  await screen.findByText('The goal is saved.');
  expect(state.asked[0]?.body).toMatchObject({ target: 12_500 });
  team('Team goal').getByText('14 of 12,500');
});

test('what was written stays when it did not arrive, and nobody says that it is saved', async () => {
  await open();
  await askForGoal();
  fill('Target', '25');
  server.use(http.put('*/api/v1/businesses/:id/goal', () => problem(500, 'server-error')));
  press('Save the goal');
  await screen.findByText(/^The goal was not saved\./);
  expect(screen.queryByText('The goal is saved.')).toBeNull();
  expect(
    dialog('Change the team goal').getByRole<HTMLInputElement>('textbox', { name: 'Target' }).value,
  ).toBe('25');
  server.use(http.get('*/api/v1/businesses/:id/plan', () => HttpResponse.error()));
  server.use(http.put('*/api/v1/businesses/:id/goal', () => HttpResponse.error()));
  press('Save the goal');
  await screen.findByText(/^The goal may not be saved\./);
});

test('nothing is asked of the server when the goal is kept', async () => {
  await open();
  await askForGoal();
  fill('Target', '25');
  press('Keep the goal');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(state.asked).toEqual([]);
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Change the goal' }));
});

test('what an agent does changes the page without a reload', async () => {
  const { has } = await open();
  has.plan = withTask('done');
  FakeEvents.live[0]?.says('task.step');
  await pass(600);
  team('Development').getByText('Erik, done');
});

test('R-17: without the server the page says how old it is', async () => {
  await open();
  server.use(http.get('*/api/v1/businesses/:id/plan', () => HttpResponse.error()));
  await pass(31_000);
  screen.getByText('Connection lost');
  screen.getByText('14 of 20');
});

test('when it did not load it can be tried again', async () => {
  server.use(http.get('*/api/v1/businesses/:id/plan', () => HttpResponse.error()));
  renderAt('/business/invoice-check');
  await screen.findByText('Connection lost');
  server.resetHandlers();
  running(fake, invoiceCheck);
  press('Try again');
  await screen.findByRole('region', { name: 'Development' });
});

test('an old link leads where every address without a page leads (F21)', async () => {
  running(fake, invoiceCheck);
  const { location } = renderAt('/business/gone');
  await screen.findByRole('heading', { level: 1, name: 'Overview' });
  expect(location()).toBe('/overview');
});

test('"Map" leads back', async () => {
  const { location } = await open();
  fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Map' }));
  expect(location()).toBe('/map');
});
