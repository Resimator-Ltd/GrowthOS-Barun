import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { now } from '../../testing/inbox';
import { answering } from '../../testing/questions';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const away = () => HttpResponse.error();
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const parts = () =>
  screen.queryAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const page = () => within(screen.getByRole('main'));

async function open() {
  const opened = renderAt('/overview');
  await screen.findByRole('heading', { level: 1, name: 'Overview' });
  await pass(300);
  return opened;
}

test('R1-Overview-FirstDay: what is good to do first, and what will be here', async () => {
  await open();
  screen.getByText('Your first day');
  expect(parts()).toEqual(['Good to do first', 'What you will see here', 'Today', 'Your Chief']);
  screen.getByRole('heading', { name: 'Your city is empty' });
  screen.getByText(
    'The first building goes up when you start an idea. The idea factory can begin today.',
  );
  screen.getByText('Three steps, about ten minutes. You can skip any of them.');
  screen.getByRole('heading', { name: 'Nothing planned' });
  const strip = document.querySelector('.go-strip')?.textContent;
  for (const text of [
    'Money in€0Fills in with your first customer',
    'Agents working1Victoria (Chief) is here',
    'Businesses0Start one from an idea',
    'Waiting for you0Questions arrive here',
  ]) {
    expect(strip).toContain(text);
  }
  screen.getByText('Ready to plan your first day');
  // F16: asking needs a model, which comes in phase 2.
  expect(screen.queryByText('Ask Victoria')).toBeNull();
});

test('F7 and R-35: one blue button, and nothing pink while nothing waits', async () => {
  await open();
  const blue = [...document.querySelectorAll('.go-btn-brand')].map((one) => one.textContent);
  expect(blue).toEqual(['Look for ideas']);
  expect(document.querySelectorAll('.go-btn-turn')).toHaveLength(0);
});

test.each([
  ['Look for ideas', '/ideas'],
  ['Open the calendar', '/calendar'],
  [/^Connect your calendar/, '/calendar'],
  [/^Set the AI budget/, '/finances'],
  [/^Tell the idea factory where to look/, '/ideas'],
])('%s leads to %s', async (button, address) => {
  const { location } = await open();
  press(button);
  await pass(100);
  expect(location()).toBe(address);
});

test('what waits comes first, with the first question to answer here', async () => {
  answering(fake);
  const { location } = await open();
  screen.getByText('Friday 25 December, 10:15');
  expect(parts()[0]).toBe('Waiting for you');
  screen.getByText('4 decisions, the oldest since yesterday');
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  expect(document.querySelectorAll('.go-btn-turn')).toHaveLength(1);
  expect(document.querySelector('.go-strip')?.textContent).toContain('Waiting for you4');
  const menu = screen.getByRole('navigation', { name: 'Main' });
  expect(within(menu).getByRole('button', { name: /^Inbox/ }).textContent).toContain('4');
  press('Open inbox');
  await pass(100);
  expect(location()).toBe('/inbox');
});

test('R1-Overview-After: an answer makes it one fewer, and can be undone', async () => {
  answering(fake);
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget' || id === 'price');
  await open();
  screen.getByText('2 decisions, the oldest since yesterday');
  press('Use €190');
  await screen.findByText('Shift swap asks €190 a month.');
  screen.getByText('1 decision, since 08:40');
  screen.getByRole('heading', { level: 3, name: 'Raise the ad budget from €450 to €600?' });
  // Not on the next pink button: a key that is held down would answer that one too.
  expect(document.activeElement?.getAttribute('role')).toBe('group');
  press('Undo');
  await screen.findByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
  expect(state.asked).toEqual([
    { path: 'answer price', body: 'yes' },
    { path: 'undo price', body: null },
  ]);
});

test('R1-Overview-Clear: nothing waits any more', async () => {
  answering(fake);
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget');
  state.inbox.answeredToday = [];
  const { location } = await open();
  press('Keep €450');
  await screen.findByText('Nothing waits for you. You answered 1 question today.');
  screen.getByText("Agents carry on with today's plan.");
  press('See your answers');
  await pass(100);
  expect(location()).toBe('/inbox');
});

test('an answer that did not arrive says so here too', async () => {
  answering(fake);
  await open();
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press('Pause trading');
  await screen.findByText('Your answer was not saved');
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  press('Send again');
  await pass(200);
  expect(state.asked).toEqual([{ path: 'answer price-data', body: 'no' }]);
});

test('with a business nothing says that the city is empty', async () => {
  answering(fake);
  state.facts = { businesses: 3, agentsWorking: 7, chief: null };
  await open();
  expect(parts()).toEqual(['Waiting for you']);
  expect(screen.queryByText('Your city is empty')).toBeNull();
  expect(screen.queryByText('Nothing planned')).toBeNull();
});

test('R1-Overview-Loading: the shape is there before the answers', async () => {
  const slow = async () => {
    await delay(3000);
    return HttpResponse.json(state.facts);
  };
  server.use(http.get('*/api/v1/overview', slow));
  renderAt('/overview');
  await screen.findByText('Opening your city');
  screen.getByText('Friday 25 December');
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  expect(document.querySelectorAll('.go-skel').length).toBeGreaterThan(1);
  await pass(3500);
  screen.getByText('Your city is empty');
});

test('R1-Overview-Offline: what was known stays, with its time', async () => {
  answering(fake);
  await open();
  server.use(
    http.get('*/api/v1/questions', away),
    http.get('*/api/v1/overview', away),
    http.get('*/api/v1/settings', away),
  );
  await pass(31_000);
  screen.getByText('Connection lost');
  // F21: no promise that an answer is sent later.
  screen.getByText('Showing what we knew at 10:15.');
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
});

test('a server that cannot say what is here can be tried again', async () => {
  server.use(http.get('*/api/v1/overview', () => problem(500, 'server-error')));
  await open();
  await screen.findByText('Connection lost');
  expect(page().queryByText('Your city is empty')).toBeNull();
  server.use(http.get('*/api/v1/overview', () => HttpResponse.json(state.facts)));
  press('Try again');
  await screen.findByText('Your city is empty');
});

test('R-05: an answer with a rule is sent again only where its box can be seen', async () => {
  answering(fake);
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget');
  const { location } = renderAt('/inbox/ad-budget');
  fireEvent.click(await screen.findByRole('checkbox', { name: /^Always do this/ }));
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  const menu = screen.getByRole('navigation', { name: 'Main' });
  fireEvent.click(within(menu).getByRole('button', { name: 'Overview' }));
  await screen.findByText('1 decision, since 08:40');
  screen.getByText('Your answer was not saved');
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
  press('Details');
  await screen.findByText('What you are deciding');
  expect(location()).toBe('/inbox/ad-budget');
  expect(state.asked).toEqual([]);
});

test('a first business is noticed without a new visit', async () => {
  await open();
  screen.getByText('Your city is empty');
  state.facts = { ...state.facts, businesses: 1 };
  await pass(31_000);
  expect(screen.queryByText('Your city is empty')).toBeNull();
});
