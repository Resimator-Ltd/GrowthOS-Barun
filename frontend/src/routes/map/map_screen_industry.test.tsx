import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { CityMap } from '../../api/map';
import { FakeEvents } from '../../testing/events';
import { busyCity, city } from '../../testing/map';
import { renderAt } from '../../testing/render';
import { fakeServer } from '../../testing/server';

const { server, state } = fakeServer();
beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const part = (name: string) => {
  const section = screen.getByRole('heading', { level: 2, name }).closest('.go-section');
  if (!(section instanceof HTMLElement)) throw new Error('no such part');
  return within(section);
};
const cards = () =>
  part('Businesses')
    .getAllByRole('button')
    .map((card) => card.textContent);

async function open(map: CityMap = busyCity, id = 'finance') {
  state.map = map;
  const page = renderAt(`/industry/${id}`);
  await screen.findByRole('heading', { level: 2, name: 'Businesses' });
  await pass(600);
  return page;
}

test('R2-Industry: its businesses, what waits in it and who works in it', async () => {
  await open();
  screen.getByRole('heading', { level: 1, name: 'Finance tech' });
  screen.getByText('2 businesses, both fully running');
  // Whoever began last stands on the card.
  expect(cards()).toEqual([
    'Invoice check1Finds mistakes in supplier invoicesFully running in 4 teams, growingCClara Test a new headline',
    'Late paymentsFully running in 4 teams, growingOOliver Read the weekly numbers',
  ]);
  const waits = part('In this industry').getAllByRole('button');
  expect(waits.map((one) => one.textContent)).toEqual([
    'Raise the ad budget from €450 to €600?Invoice check',
  ]);
  const now = part('Happening now');
  expect(now.getAllByRole('listitem').map((one) => one.textContent)).toEqual([
    expect.stringMatching(/^Clara.*Test a new headline, Invoice check/),
    expect.stringMatching(/^Oliver.*Read the weekly numbers, Late payments/),
    expect.stringMatching(/^Erik.*Fix the PDF import, Invoice check/),
  ]);
  // Money, customers and goals wait for their sources (F28).
  expect(screen.getByRole('main').textContent).not.toMatch(/customers|a month|Together/i);
});

test('R2-Industry-One: one business, where nothing waits and nobody is at a task', async () => {
  await open(city, 'food');
  screen.getByRole('heading', { level: 1, name: 'Restaurant & hospitality tech' });
  screen.getByText('1 business');
  expect(cards()).toEqual(['Table notesLaunching 1 agent']);
  part('In this industry').getByText('Nothing waits for you here.');
  part('Happening now').getByText('Nobody is at a task right now.');
});

test('the line under the name counts only what really runs (R-09)', async () => {
  const [finance, ...others] = city.industries;
  const [invoices, late] = finance?.businesses ?? [];
  if (!finance || !invoices || !late) throw new Error('no businesses');
  const having = (...businesses: (typeof late)[]) => ({
    ...city,
    industries: [{ ...finance, businesses }, ...others],
  });
  await open(having(invoices));
  screen.getByText('1 business, fully running');
  const says = async (words: string, ...businesses: (typeof late)[]) => {
    state.map = having(...businesses);
    act(() => {
      FakeEvents.live[0]?.says('task.step');
    });
    await screen.findByText(words);
  };
  const paused = { ...late, working: 0 };
  await says('2 businesses, 1 fully running', invoices, paused);
  await says('2 businesses, none fully running', { ...invoices, working: 0 }, paused);
  await says('3 businesses, all fully running', invoices, late, { ...late, id: 'third' });
  await says('2 businesses, 1 fully running', invoices, { ...late, running: 'partly' });
});

test('a business with somebody who stands still is not counted as fully running (R-09)', async () => {
  const [finance, ...others] = city.industries;
  if (!finance) throw new Error('no industry');
  const businesses = finance.businesses.map((one) => ({ ...one, agents: 4, working: 1 }));
  await open({ ...city, industries: [{ ...finance, businesses }, ...others] });
  screen.getByText('2 businesses, none fully running');
  expect(cards()[1]).toContain('3 agents stopped or paused');
});

test('two businesses with one name are not mixed up', async () => {
  const [finance, food] = busyCity.industries;
  const [invoices] = finance?.businesses ?? [];
  if (!finance || !food || !invoices) throw new Error('no business');
  const twin = { ...invoices, id: 'twin', questions: 0 };
  await open({ ...busyCity, industries: [finance, { ...food, businesses: [twin] }] }, 'food');
  expect(cards()).toEqual([
    'Invoice checkFinds mistakes in supplier invoicesFully running in 4 teams, growing',
  ]);
  part('In this industry').getByText('Nothing waits for you here.');
  part('Happening now').getByText('Nobody is at a task right now.');
});

test('on one card stands only who works for that business', async () => {
  const [finance, ...others] = busyCity.industries;
  const [invoices] = finance?.businesses ?? [];
  if (!finance || !invoices) throw new Error('no business');
  const businesses = [invoices, { ...invoices, id: 'twin' }];
  await open({ ...busyCity, industries: [{ ...finance, businesses }, ...others] });
  expect(cards()[0]).toContain('Clara');
  expect(cards()[1]).not.toContain('Clara');
});

test.each([
  ['Whole city', '/map'],
  [/Late payments/, '/business/late-payments'],
  [/^Raise the ad budget/, '/inbox/ad-budget'],
])('%s leads to %s', async (name, to) => {
  const { location } = await open();
  fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name }));
  await vi.waitFor(() => {
    expect(location()).toBe(to);
  });
});

test('an industry that is not there opens Overview (F21)', async () => {
  state.map = city;
  const { location } = renderAt('/industry/gone');
  await vi.waitFor(() => {
    expect(location()).toBe('/overview');
  });
});

test('an industry that came since the last look is waited for', async () => {
  state.map = { ...city, industries: [] };
  const { follow, location } = renderAt('/map');
  await screen.findByRole('searchbox');
  state.map = busyCity;
  follow('/industry/finance');
  await screen.findByRole('heading', { level: 1, name: 'Finance tech' });
  expect(location()).toBe('/industry/finance');
});

test('a step of an agent shows at once', async () => {
  await open(city);
  part('Happening now').getByText('Nobody is at a task right now.');
  state.map = busyCity;
  act(() => {
    FakeEvents.live[0]?.says('task.step');
  });
  await part('Happening now').findByText('Test a new headline, Invoice check');
});

test('while it opens it says so, and has a way back', async () => {
  server.use(http.get('*/api/v1/map', () => delay('infinite')));
  renderAt('/industry/finance');
  await pass(2_000);
  screen.getByRole('heading', { level: 1, name: 'Industry' });
  screen.getByText('Opening your city');
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  screen.getByRole('button', { name: 'Whole city' });
});

test('without the server it says so, and comes after all', async () => {
  state.map = city;
  server.use(http.get('*/api/v1/map', () => HttpResponse.error()));
  renderAt('/industry/finance');
  await screen.findByText('Connection lost');
  server.resetHandlers();
  await pass(600);
  const again = screen.getByRole('button', { name: 'Try again' });
  again.focus();
  fireEvent.click(again);
  await screen.findByRole('heading', { level: 1, name: 'Finance tech' });
  // The button is gone, and the keyboard goes on in the page.
  await vi.waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('main'));
  });
});

test('a lost connection is said once, and not above the page too', async () => {
  server.use(http.get('*/api/v1/map', () => HttpResponse.error()));
  renderAt('/industry/finance');
  await screen.findByText('Connection lost');
  server.use(http.get('*/api/v1/settings', () => HttpResponse.error()));
  await pass(61_000);
  expect(screen.getAllByText('Connection lost')).toHaveLength(1);
});

test('R-17: an old page says how old it is', async () => {
  vi.setSystemTime(new Date('2026-12-25T10:15:00+02:00'));
  await open();
  server.use(http.get('*/api/v1/map', () => HttpResponse.error()));
  await pass(31_000);
  await screen.findByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
  expect(cards()).toHaveLength(2);
});
