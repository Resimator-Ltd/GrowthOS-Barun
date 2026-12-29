import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Chart } from '../../api/agents';
import { agents } from '../../testing/agents';
import { chart, oneBusiness } from '../../testing/chart';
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
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const serve = (data: Chart) => {
  server.use(http.get('*/api/v1/agents/chart', () => HttpResponse.json(data)));
};
/** Each list by its name, with the line under the name and who is in it. */
const lists = () =>
  screen
    .getAllByRole('list')
    .filter((list) => list.getAttribute('aria-labelledby'))
    .map((list) => [
      list.parentElement?.querySelector('h3')?.textContent,
      list.parentElement?.querySelector('p')?.textContent,
      within(list)
        .getAllByRole('button')
        .map((button) => button.querySelector('b')?.textContent ?? button.textContent),
    ]);

async function open(data: Chart) {
  serve(data);
  const page = renderAt('/agents');
  await screen.findByText('The owner');
  await pass(600);
  return page;
}

test('R7-Chart: who reports to whom, as named lists in order', async () => {
  await open(chart);
  screen.getByText('Who reports to whom. 15 agents.');
  expect(
    screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent),
  ).toEqual(['You', 'Shared teams', 'Businesses']);
  expect(lists().map(([name, note]) => [name, note])).toEqual([
    ['Headquarters', 'Report to you'],
    // R-10
    ['Auditors', 'Report to you, not to the managers'],
    ['Idea factory', 'Report to Victoria'],
    ['Memory', 'Reports to Victoria'],
    ['Invoice check', '3 agents, report to Maya'],
    ['Late payments', '1 agent, reports to you'],
    ['Table notes', '1 agent, reports to you'],
    ['Quote maker', '1 agent, reports to you'],
  ]);
  screen.getByText('Showing 4 of 5, the largest first.');
  // What waits for the hiring form and for later phases is not there.
  screen.getByRole('button', { name: 'Models' });
  for (const name of ['Hire an agent', 'Copy an agent', 'Hire', 'Performance']) {
    expect(screen.queryByRole('button', { name })).toBeNull();
  }
});

test('R7-Chart-All: every business, and back to four', async () => {
  await open(chart);
  press('All 5');
  screen.getByText('All 5 businesses, 7 agents.');
  screen.getByRole('list', { name: 'Stock count' });
  press('Show 4');
  expect(screen.queryByRole('list', { name: 'Stock count' })).toBeNull();
});

test('R7-Chart-One: with one business each agent says to whom it reports', async () => {
  await open(oneBusiness);
  screen.getByText('One business so far. Shared teams appear when there are two.');
  expect(screen.queryByRole('heading', { name: 'Shared teams' })).toBeNull();
  const team = within(screen.getByRole('list', { name: 'Order watch' }));
  team.getByText('Reports to Victoria');
  team.getByText('Reports to Rosa');
  expect(screen.queryByRole('button', { name: /^All/ })).toBeNull();
  // The one of headquarters reports to the owner.
  screen.getByText('Reports to you');
});

test('every agent opens its page, by keyboard too', async () => {
  state.agent = agents.working;
  const { location } = await open(chart);
  const clara = within(screen.getByRole('list', { name: 'Invoice check' })).getByRole('button', {
    name: /^Clara/,
  });
  expect(clara.tagName).toBe('BUTTON');
  fireEvent.click(clara);
  await vi.waitFor(() => {
    expect(location()).toBe('/agent/clara');
  });
});

test('who does not report to the same person says so, and the card does not', async () => {
  const [invoices, ...others] = chart.businesses;
  if (!invoices) throw new Error('no business');
  const [maya, erik, clara] = invoices.agents;
  if (!maya || !erik || !clara) throw new Error('no agents');
  const team = [maya, { ...erik, reportsTo: null }, clara];
  const [victoria, noah] = chart.headquarters;
  if (!victoria || !noah) throw new Error('no headquarters');
  await open({
    ...chart,
    headquarters: [victoria, { ...noah, reportsTo: 'Victoria' }],
    businesses: [{ ...invoices, reportsTo: null, mixed: true, agents: team }, ...others],
  });
  const said = lists().map(([name, note]) => [name, note]);
  expect(said).toContainEqual(['Headquarters', '2 agents']);
  expect(said).toContainEqual(['Invoice check', '3 agents']);
  const rows = (name: string) =>
    within(screen.getByRole('list', { name }))
      .getAllByText(/^Reports to/)
      .map((row) => row.textContent);
  expect(rows('Headquarters')).toEqual(['Reports to you', 'Reports to Victoria']);
  expect(rows('Invoice check')).toEqual(['Reports to you', 'Reports to you', 'Reports to Maya']);
  // Where the card says it, the rows do not.
  expect(within(screen.getByRole('list', { name: 'Memory' })).queryByText(/^Reports/)).toBeNull();
});

test('one business beside shared teams does not say that they are still to come', async () => {
  await open({ ...oneBusiness, shared: chart.shared });
  screen.getByRole('heading', { name: 'Shared teams' });
  screen.getByText('One business so far.');
});

test('a business without agents of its own is still there', async () => {
  await open({
    ...chart,
    businesses: [{ id: 'empty', name: 'Care rota', reportsTo: null, mixed: false, agents: [] }],
  });
  const card = screen.getByRole('heading', { level: 3, name: 'Care rota' }).parentElement;
  expect(card?.textContent).toBe('Care rota0 agents');
  expect(screen.queryByRole('list', { name: 'Care rota' })).toBeNull();
});

test('Settings leads to it', async () => {
  const { location } = renderAt('/settings');
  fireEvent.click(await screen.findByRole('button', { name: /^Agents/ }));
  await screen.findByRole('heading', { level: 1, name: 'Company chart' });
  expect(location()).toBe('/agents');
});

test('R7-Chart-Loading: the parts stand there before the agents come', async () => {
  server.use(http.get('*/api/v1/agents/chart', () => delay('infinite')));
  renderAt('/agents');
  await screen.findByText('Opening the chart');
  expect(
    screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent),
  ).toEqual(['You', 'Shared teams', 'Businesses']);
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
});

test('a company without agents says so', async () => {
  await open({ agents: 0, headquarters: [], auditors: [], shared: [], businesses: [] });
  screen.getByText('No agents yet');
  screen.getByText('Who reports to whom. 0 agents.');
});

test('without the server the page says so, and comes after all', async () => {
  server.use(http.get('*/api/v1/agents/chart', () => HttpResponse.error()));
  renderAt('/agents');
  await screen.findByText('Connection lost');
  serve(chart);
  press('Try again');
  await screen.findByText('The owner');
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('it belongs to Settings, and goes back there', async () => {
  const { location } = await open(chart);
  const menu = within(screen.getByRole('navigation', { name: 'Main' }));
  expect(menu.getByRole('button', { name: 'Settings' }).getAttribute('aria-current')).toBe('page');
  fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Settings' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/settings');
  });
});
