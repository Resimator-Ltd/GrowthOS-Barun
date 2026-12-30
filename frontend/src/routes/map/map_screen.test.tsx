import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { CityMap, MapBusiness } from '../../api/map';
import { FakeEvents } from '../../testing/events';
import { city, emptyCity } from '../../testing/map';
import { renderAt } from '../../testing/render';
import { fakeServer } from '../../testing/server';

const { server, state } = fakeServer();
beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  state.map = city;
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const place = (name: string) => within(screen.getByRole('region', { name }));
const places = () =>
  within(screen.getByRole('main'))
    .queryAllByRole('region')
    .map((region) => region.getAttribute('aria-label'));
const look = (letters: string) => {
  fireEvent.change(screen.getByRole('searchbox', { name: 'Find a business or a place' }), {
    target: { value: letters },
  });
};

async function open(map: CityMap = city) {
  state.map = map;
  const page = renderAt('/map');
  await screen.findByRole('searchbox');
  await pass(600);
  return page;
}

test('R2-Map-List: every place is a row, and every business a button in its place', async () => {
  await open();
  screen.getByRole('heading', { level: 1, name: 'Map' });
  expect(places()).toEqual([
    'Idea factory',
    'R&D lab',
    'Production',
    'Finance tech',
    'Restaurant & hospitality tech',
    'Without an industry',
    'Headquarters',
    'Private home',
  ]);
  place('Production').getByText('2 businesses being validated, designed and built.');
  place('Finance tech').getByText('2 businesses.');
  place('Restaurant & hospitality tech').getByText('1 business.');
  place('Headquarters').getByText('Victoria (Chief) and 4 others.');
  const cards = (name: string) =>
    place(name)
      .getAllByRole('listitem')
      .map((card) => card.textContent);
  expect(cards('Production')).toEqual([
    'Route day1Plans the day for delivery driversValidating 2 agents',
    'Expense notesReceipts from a photoDesigning 2 agents',
  ]);
  expect(cards('Finance tech')).toEqual([
    'Invoice check1Finds mistakes in supplier invoicesFully running in 4 teams',
    'Late paymentsFully running in 4 teams',
  ]);
  // The city, money and goals wait for their phases (F27, F28).
  expect(screen.queryByRole('button', { name: 'City' })).toBeNull();
  expect(screen.getByRole('main').textContent).not.toMatch(/customers|a month|talks/i);
});

test('health is a shape with its word, and nothing where nobody measured it', async () => {
  await open();
  const health = (name: string) =>
    within(screen.getByRole('button', { name: new RegExp(name) }))
      .queryAllByRole('img')
      .map((mark) => mark.getAttribute('aria-label'));
  expect(health('Route day')).toEqual(['Act']);
  expect(health('Table notes')).toEqual(['Watch']);
  expect(health('Late payments')).toEqual(['Good']);
  expect(health('Quote maker')).toEqual([]);
});

test('after a stop nothing is called running, and a stage stays what it is', async () => {
  const stand = (businesses: MapBusiness[]) =>
    businesses.map((business) => ({ ...business, working: 0 }));
  const [finance, food] = city.industries;
  if (!finance || !food) throw new Error('no industries');
  await open({
    ...city,
    working: 0,
    production: stand(city.production),
    industries: [{ ...finance, businesses: stand(finance.businesses) }, food],
  });
  expect(screen.getByRole('button', { name: /^Good Invoice check/ }).textContent).toMatch(
    /Stopped or paused in 4 teams$/,
  );
  expect(screen.getByRole('button', { name: /Route day/ }).textContent).toMatch(
    /Validating 2 agents, stopped or paused$/,
  );
  screen.getByText('46 agents in 6 businesses, all stopped or paused');
});

test('a paused business is called paused, also while somebody finishes a step', async () => {
  const [finance, ...others] = city.industries;
  const [invoices, ...rest] = finance?.businesses ?? [];
  if (!finance || !invoices) throw new Error('no business');
  const paused = { ...invoices, paused: true, working: 1, agents: 5 };
  await open({
    ...city,
    industries: [{ ...finance, businesses: [paused, ...rest] }, ...others],
  });
  screen.getByRole('button', { name: /Invoice check.*Paused in 4 teams$/ });
});

test('some who stand still are counted', async () => {
  const [route] = city.production;
  const [quotes] = city.others;
  if (!route || !quotes) throw new Error('no businesses');
  await open({
    ...city,
    working: 44,
    production: [{ ...route, working: 1 }],
    others: [{ ...quotes, agents: 5, working: 4 }],
  });
  expect(screen.getByRole('button', { name: /Route day/ }).textContent).toMatch(
    /Validating 2 agents, 1 stopped or paused$/,
  );
  expect(screen.getByRole('button', { name: /Quote maker/ }).textContent).toMatch(
    /Partly running in 1 team, 1 agent stopped or paused$/,
  );
  screen.getByText('46 agents in 6 businesses, 2 stopped or paused');
});

test('what waits for the owner is counted where it is, and opens the question', async () => {
  const { location } = await open();
  const waits = (name: string) => place(name).queryAllByLabelText(/for you$/).length;
  // On the place and on its business.
  expect(waits('Production')).toBe(2);
  expect(waits('Finance tech')).toBe(2);
  expect(waits('Restaurant & hospitality tech')).toBe(0);
  expect(waits('Idea factory')).toBe(1);
  expect(waits('R&D lab')).toBe(0);
  expect(waits('Headquarters')).toBe(1);
  expect(waits('Without an industry')).toBe(2);
  screen.getByRole('heading', { level: 2, name: '3 decisions for you' });
  press(/^Raise the ad budget/);
  await vi.waitFor(() => {
    expect(location()).toBe('/inbox/ad-budget');
  });
});

test('it says who is at what now', async () => {
  await open();
  screen.getByText('46 agents in 6 businesses');
  screen.getByText('Check old phones, Job photos');
  screen.getByText('10:14');
  screen.getByText('Read the forums');
});

test('a step of an agent shows at once', async () => {
  await open();
  state.map = { ...city, now: [] };
  FakeEvents.live[0]?.says('task.step');
  await screen.findByText('Nobody is at a task right now.');
});

test.each([
  ['Open Idea factory', '/ideas', 'Idea factory'],
  ['Open R&D lab', '/lab', 'R&D lab'],
  ['Open Production', '/production', 'Production'],
  ['Open Private home', '/private', 'Private'],
])('%s opens a page that says that it is not built yet', async (name, path, title) => {
  const { location } = await open();
  press(name);
  await screen.findByRole('heading', { name: 'Not built yet' });
  expect(location()).toBe(path);
  screen.getByRole('heading', { level: 1, name: title });
});

test.each([
  [/Invoice check1/, '/business/invoice-check', 'Invoice check'],
  [/^Quote maker/, '/business/quote-maker', 'Quote maker'],
])('the card %s opens the business', async (name, path, title) => {
  const { location } = await open();
  const card = screen.getAllByRole('button').find(({ textContent }) => name.test(textContent));
  if (!card) throw new Error('no such card');
  fireEvent.click(card);
  await screen.findByRole('heading', { level: 1, name: title });
  expect(location()).toBe(path);
  await screen.findByRole('region', { name: 'Team' });
});

test('Headquarters opens the company chart', async () => {
  const { location } = await open();
  press('Open Headquarters');
  await screen.findByRole('heading', { level: 1, name: 'Company chart' });
  expect(location()).toBe('/agents');
});

test('a page that hangs under the map belongs to it and goes back there', async () => {
  const { location } = renderAt('/business/invoice-check');
  await screen.findByRole('heading', { level: 1, name: 'Invoice check' });
  const menu = within(screen.getByRole('navigation', { name: 'Main' }));
  expect(menu.getByRole('button', { name: 'Map' }).getAttribute('aria-current')).toBe('page');
  fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Map' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/map');
  });
});

test('the search finds places with all that is in them, and single businesses', async () => {
  await open();
  look('finance');
  expect(places()).toEqual(['Finance tech']);
  expect(place('Finance tech').getAllByRole('listitem')).toHaveLength(2);
  look('  ROUTE ');
  expect(places()).toEqual(['Production']);
  expect(place('Production').getAllByRole('listitem')).toHaveLength(1);
  // Also by what it does.
  look('supplier');
  place('Finance tech').getByText('Invoice check');
  look('slack');
  expect(places()).toEqual([]);
  within(screen.getByRole('status', { name: '' })).getByText(
    'No business or place matches "slack"',
  );
  press('Clear the search');
  expect(places()).toHaveLength(8);
  expect(document.activeElement).toBe(screen.getByRole('searchbox'));
});

test('an empty city says how it begins, and has its places all the same', async () => {
  await open(emptyCity);
  screen.getByText('Your city is empty');
  expect(places()).toEqual([
    'Idea factory',
    'R&D lab',
    'Production',
    'Headquarters',
    'Private home',
  ]);
  place('Headquarters').getByText('Nobody works here yet.');
  screen.getByRole('heading', { level: 2, name: 'Decisions for you' });
  screen.getByText('Nothing waits for you here.');
  screen.getByText('0 agents in 0 businesses');
});

test('while it opens it says so, and without the server too', async () => {
  server.use(http.get('*/api/v1/map', () => delay('infinite'), { once: true }));
  const { follow } = renderAt('/map');
  await screen.findByText('Opening your city');
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  follow('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
});

test('without the server the map says so, and comes after all', async () => {
  server.use(http.get('*/api/v1/map', () => HttpResponse.error()));
  renderAt('/map');
  await screen.findByText('Connection lost');
  server.use(http.get('*/api/v1/map', () => HttpResponse.json(city)));
  press('Try again');
  await screen.findByRole('searchbox');
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('it asks again by itself, and says from when it is when no answer comes', async () => {
  vi.setSystemTime(new Date('2026-12-25T10:15:00+02:00'));
  await open();
  state.map = { ...city, now: [] };
  await pass(31_000);
  screen.getByText('Nobody is at a task right now.');
  server.use(http.get('*/api/v1/map', () => HttpResponse.error()));
  await pass(31_000);
  screen.getByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
  expect(places()).toHaveLength(8);
});
