import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { agents } from '../../testing/agents';
import { chart } from '../../testing/chart';
import { city } from '../../testing/map';
import { renderAt } from '../../testing/render';
import { fakeServer } from '../../testing/server';

const { server, state } = fakeServer();
const seen = vi.fn();
beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  // The browser of the tests has no size, so nothing scrolls in it.
  Element.prototype.scrollIntoView = seen;
  seen.mockClear();
  state.map = city;
  state.chart = chart;
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const keys = (more: object = { ctrlKey: true }) =>
  fireEvent.keyDown(document.activeElement ?? document.body, { key: 'k', ...more });
const field = () => screen.getByRole('combobox', { name: 'Go to' });
const type = (letters: string) => {
  fireEvent.change(field(), { target: { value: letters } });
};
const press = (key: string, more: object = {}) => fireEvent.keyDown(field(), { key, ...more });
const options = () => screen.queryAllByRole('option').map((option) => option.textContent.trim());
const chosen = () => screen.getByRole('option', { selected: true }).textContent.trim();

async function open(address = '/calendar') {
  const page = renderAt(address);
  await screen.findByRole('navigation', { name: 'Main' });
  await pass(600);
  keys();
  await waitFor(() => {
    expect(screen.queryByText('Loading businesses and agents')).toBeNull();
  });
  return page;
}

test.each([{ ctrlKey: true }, { metaKey: true }])(
  'R8-Command: %o with K opens it, and closes it',
  async (more) => {
    renderAt('/calendar');
    await screen.findByRole('navigation', { name: 'Main' });
    expect(screen.queryByRole('dialog')).toBeNull();
    // The browser has its own use for this key.
    expect(keys(more)).toBe(false);
    expect(document.activeElement).toBe(field());
    keys({ ...more, repeat: true });
    field();
    keys(more);
    expect(screen.queryByRole('dialog')).toBeNull();
  },
);

test('K alone, or with more keys, is only a letter', async () => {
  renderAt('/calendar');
  await screen.findByRole('navigation', { name: 'Main' });
  keys({});
  keys({ ctrlKey: true, shiftKey: true });
  keys({ ctrlKey: true, altKey: true });
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('it finds pages, businesses, industries and agents, each with what it is', async () => {
  await open();
  expect(options().slice(0, 3)).toEqual([
    'InboxPage',
    'Stop all agentsEmergency stop',
    'NightChange the look',
  ]);
  type('invoice');
  expect(options().slice(0, 1)).toEqual(['Invoice checkBusiness, Finance tech']);
  type('clara');
  expect(options()).toEqual(['CClaraAds manager, Invoice check']);
  type('victoria');
  expect(options()).toEqual(['VVictoriaChief, Headquarters']);
  type('iris');
  expect(options()).toEqual(['IIrisGuard, Auditors']);
  type('finance tech');
  expect(options()[0]).toBe('Finance techIndustry');
  type('company');
  expect(options()).toEqual(['Company chartPage']);
  type('route');
  expect(options()).toEqual(['Route dayBusiness, Validating']);
  // Calling and asking come later.
  type('call');
  expect(options()).toEqual([]);
  screen.getByText('Nothing is called that.');
});

test('what begins with the letters comes first, whatever its kind', async () => {
  await open();
  type('ma');
  expect(options()[0]).toBe('MapPage');
  type('  STOP ');
  expect(options()[0]).toBe('Stop all agentsEmergency stop');
});

test('arrows move and stay in the list, Enter picks', async () => {
  const { location } = await open();
  const all = options();
  expect(chosen()).toBe(all[0]);
  press('ArrowUp');
  expect(chosen()).toBe(all[0]);
  press('ArrowDown');
  press('ArrowDown');
  expect(chosen()).toBe(all[2]);
  // One further down comes into view.
  expect(seen).toHaveBeenLastCalledWith({ block: 'nearest' });
  expect(field().getAttribute('aria-activedescendant')).toBe(
    screen.getByRole('option', { selected: true }).id,
  );
  press('End');
  expect(chosen()).toBe(all[2]);
  // Other letters begin at the top again.
  type('map');
  expect(chosen()).toBe('MapPage');
  press('Enter');
  await vi.waitFor(() => {
    expect(location()).toBe('/map');
  });
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('an agent opens its page, and the keyboard goes on there', async () => {
  state.agent = agents.working;
  const { location } = await open();
  type('clara');
  press('Enter');
  await screen.findByRole('heading', { level: 1, name: /^Clara/ });
  expect(location()).toBe('/agent/clara');
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('a business and an industry open their pages, by mouse too', async () => {
  const { location } = await open();
  type('route');
  fireEvent.click(screen.getByRole('option'));
  await screen.findByRole('heading', { level: 1, name: 'Route day' });
  expect(location()).toBe('/business/route-day');
  keys();
  type('finance tech');
  press('Enter');
  await screen.findByRole('heading', { level: 1, name: 'Finance tech' });
  expect(location()).toBe('/industry/finance');
});

test('two agents with one name are two', async () => {
  const [first, ...others] = chart.shared;
  if (!first) throw new Error('no team');
  const twin = { id: 'other-clara', name: 'Clara', role: 'Writer', face: null, reportsTo: null };
  state.chart = { ...chart, shared: [{ ...first, agents: [twin] }, ...others] };
  await open();
  type('clara');
  expect(options()).toHaveLength(2);
  press('ArrowDown');
  expect(screen.getAllByRole('option', { selected: true })).toHaveLength(1);
});

test('Escape and a press beside it close it, and the keyboard is where it was', async () => {
  renderAt('/calendar');
  const item = await screen.findByRole('button', { name: 'Memory' });
  item.focus();
  keys();
  press('Tab');
  expect(document.activeElement).toBe(field());
  press('Escape');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(item);
  keys();
  const scrim = screen.getByRole('dialog').parentElement;
  if (!scrim) throw new Error('nothing behind it');
  fireEvent.mouseDown(screen.getByRole('dialog'));
  field();
  fireEvent.mouseDown(scrim);
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(item);
});

test('"stop" asks as Settings does, and only the yes stops anything (R-09)', async () => {
  const asked: string[] = [];
  server.use(
    http.get('*/api/v1/stop-all', () =>
      HttpResponse.json({ stopped: 0, of: 46, stoppedAt: null, teams: [] }),
    ),
    http.post('*/api/v1/stop-all', () => {
      asked.push('stop');
      return new HttpResponse(null, { status: 204 });
    }),
  );
  const { location } = await open();
  type('stop');
  press('Enter');
  const asks = within(await screen.findByRole('dialog', { name: 'Stop all 46 agents?' }));
  // Enter that is held down only closes it.
  expect(document.activeElement?.textContent).not.toBe('Stop all agents');
  await pass(600);
  fireEvent.click(asks.getByRole('button', { name: 'Keep them working' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(asked).toEqual([]);

  keys();
  type('stop');
  press('Enter');
  const again = within(await screen.findByRole('dialog', { name: 'Stop all 46 agents?' }));
  await pass(600);
  fireEvent.click(again.getByRole('button', { name: 'Stop all agents' }));
  await vi.waitFor(() => {
    expect(asked).toEqual(['stop']);
  });
  // That page tells how far it is.
  expect(location()).toBe('/settings');
});

test('when every agent is stopped already, Settings says so', async () => {
  const team = { id: 'invoices', name: 'Invoice check', agents: 5, stopped: true };
  const at = '2026-12-25T10:15:00+02:00';
  state.stop = { stopped: 5, of: 5, stoppedAt: at, teams: [team] };
  const { location } = await open();
  type('stop');
  press('Enter');
  await screen.findByText('All 5 agents are stopped');
  expect(location()).toBe('/settings');
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('Settings says that it is reachable from here', async () => {
  renderAt('/settings');
  await screen.findByText('Also reachable with Ctrl K, then "stop".');
});

test('it does not open over a question', async () => {
  await open();
  type('stop');
  press('Enter');
  await screen.findByRole('dialog', { name: /^Stop all/ });
  keys();
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
  expect(screen.queryByRole('combobox')).toBeNull();
});

test('the look changes from here', async () => {
  await open();
  type('night');
  press('Enter');
  await waitFor(() => {
    expect(document.querySelector<HTMLElement>('.go')?.dataset.theme).toBe('dark');
  });
  expect(screen.queryByRole('dialog')).toBeNull();
  keys();
  type('day');
  expect(options()).toContain('DayChange the look');
});

test('while businesses and agents are on their way it says so, and pages are there', async () => {
  server.use(
    http.get('*/api/v1/map', () => delay('infinite')),
    http.get('*/api/v1/agents/chart', () => delay('infinite')),
  );
  renderAt('/calendar');
  await screen.findByRole('navigation', { name: 'Main' });
  keys();
  type('clara');
  screen.getByText('Loading businesses and agents');
  expect(screen.queryByText('Nothing is called that.')).toBeNull();
  type('memory');
  expect(options()).toEqual(['MemoryPage']);
});

test('when they did not come it says that they are missing', async () => {
  server.use(http.get('*/api/v1/agents/chart', () => HttpResponse.error()));
  renderAt('/calendar');
  await screen.findByRole('navigation', { name: 'Main' });
  keys();
  await screen.findByText('Not all businesses and agents are here. Check your connection.');
  type('clara');
  expect(screen.queryByText('Nothing is called that.')).toBeNull();
});

test('nobody who is not signed in can open it', async () => {
  state.signedIn = false;
  renderAt('/sign-in');
  await screen.findByLabelText('Email');
  keys();
  expect(screen.queryByRole('dialog')).toBeNull();
});
