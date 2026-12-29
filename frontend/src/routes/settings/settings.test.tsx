import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { StopState } from '../../api/stop';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const { server, state } = fakeServer();

/** The teams of `R8-Stopped`, and the seven that it only counts: 46 agents in all. */
const sizes: [string, number][] = [
  ['Headquarters and auditors', 5],
  ['Invoice check', 5],
  ['Late payments', 5],
  ['Trading, on paper', 3],
  ['Idea factory', 4],
  ['R&D lab', 4],
  ['Memory', 4],
  ['Table notes', 4],
  ['Quote maker', 4],
  ['Route day', 4],
  ['Shift swap', 4],
];
const at1026 = '2026-12-25T08:26:00.123456Z';

/** What the server says when the stop holds every team but the `started` ones. */
function stopped(count: number, started: string[] = []): StopState {
  return {
    stopped: count,
    of: 46,
    stoppedAt: at1026,
    teams: sizes.map(([name, agents]) => ({
      id: `team ${name}`,
      name,
      agents,
      stopped: !started.includes(name),
    })),
  };
}
const working = (): StopState => ({
  ...stopped(
    0,
    sizes.map(([name]) => name),
  ),
  stoppedAt: null,
});

const away = () => HttpResponse.error();
const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const side = () => screen.getByRole('heading', { name: 'Emergency stop' }).closest('.go-section');
const stopButton = () => within(side() as HTMLElement).getByRole('button');

beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:26:30+02:00'), shouldAdvanceTime: true });
  state.stop = working();
  server.use(
    http.post('*/api/v1/stop-all', async ({ request }) => {
      state.asked.push({ path: 'stop', body: await request.json() });
      state.stop = stopped(31);
      return HttpResponse.json(state.stop);
    }),
    http.post<{ id: string }>('*/api/v1/teams/:id/start', async ({ request, params }) => {
      const id = decodeURIComponent(params.id);
      state.asked.push({ path: id, body: await request.json() });
      await delay(100);
      const teams = state.stop.teams.map((team) =>
        team.id === id ? { ...team, stopped: false } : team,
      );
      const held = teams.filter((team) => team.stopped);
      state.stop = {
        ...state.stop,
        teams,
        stopped: held.reduce((sum, { agents }) => sum + agents, 0),
        stoppedAt: held.length > 0 ? state.stop.stoppedAt : null,
      };
      return HttpResponse.json(state.stop);
    }),
  );
});
afterEach(() => {
  vi.useRealTimers();
});

async function open() {
  const app = renderAt('/settings');
  await screen.findByRole('heading', { level: 1, name: 'Settings' });
  // The first answer about the stop.
  await pass(50);
  return app;
}
async function confirm() {
  fireEvent.click(stopButton());
  fireEvent.click(
    within(screen.getByRole('dialog')).getByRole('button', { name: 'Stop all agents' }),
  );
  await pass(50);
}

test('R8-Settings: the look, the language, the company and who is signed in', async () => {
  await open();
  expect(
    screen.getByText('Day or night, language, and one button that stops all agents.'),
  ).toBeTruthy();
  expect(screen.getByRole<HTMLInputElement>('radio', { name: 'Day' }).checked).toBe(true);
  expect(screen.getByText('Night from sunset in Helsinki')).toBeTruthy();
  expect(screen.getByText('Agents answer in the language you write in.')).toBeTruthy();
  expect(screen.getByText('Signed in as owner@example.com.')).toBeTruthy();
  expect(stopButton().textContent.trim()).toBe('Stop all agents');
  // Left out until they work (F16, F21).
  for (const later of [/Alerts/, /Morning call/, /real money/, /live trading/i]) {
    expect(screen.queryByText(later)).toBeNull();
  }
  // Nothing has to be saved.
  expect(screen.queryByRole('button', { name: /save/i })).toBeNull();
  expect(screen.queryByText(/stopped/)).toBeNull();
});

test('the look changes at once and is kept', async () => {
  await open();
  fireEvent.click(screen.getByRole('radio', { name: 'Night' }));
  expect(document.querySelector<HTMLElement>('.go')?.dataset.theme).toBe('dark');
  await waitFor(() => {
    expect(state.settings.look).toBe('night');
  });
  fireEvent.click(screen.getByRole('radio', { name: /Follow the sun/ }));
  await waitFor(() => {
    expect(state.settings.look).toBe('auto');
  });
  // The sun is up in Helsinki.
  expect(document.querySelector<HTMLElement>('.go')?.dataset.theme).toBeUndefined();
  expect(screen.getByRole<HTMLInputElement>('radio', { name: /Follow the sun/ }).checked).toBe(
    true,
  );
});

test.each([
  ['Performance', '/agents/performance', 'Agent performance', 'Settings'],
  ['Private settings', '/private/settings', 'Private', 'Private'],
])('%s opens %s, which says that it is not built yet', async (label, path, title, item) => {
  const { location } = await open();
  fireEvent.click(screen.getByRole('button', { name: new RegExp(`^${label}`) }));
  expect(await screen.findByRole('heading', { level: 1, name: title })).toBeTruthy();
  expect(location()).toBe(path);
  expect(screen.getByRole('heading', { name: 'Not built yet' })).toBeTruthy();
  const menu = within(screen.getByRole('navigation', { name: 'Main' }));
  expect(menu.getByRole('button', { name: item }).getAttribute('aria-current')).toBe('page');
});

test('Costs and access opens its page', async () => {
  const { location } = await open();
  fireEvent.click(screen.getByRole('button', { name: /^Costs and access/ }));
  expect(await screen.findByRole('heading', { level: 1, name: 'Costs and access' })).toBeTruthy();
  expect(await screen.findByRole('heading', { name: 'Model providers' })).toBeTruthy();
  expect(location()).toBe('/access');
});

test('the owner signs out', async () => {
  const { location } = await open();
  fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  expect(location()).toBe('/sign-in');
  expect(state.signedIn).toBe(false);
});

test('signing out that fails says so and can be tried again', async () => {
  const { location } = await open();
  server.use(http.delete('*/api/v1/auth/session', away, { once: true }));
  fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
  expect((await screen.findByRole('alert')).textContent).toBe(
    'You are still signed in. Check your connection, then try again.',
  );
  expect(location()).toBe('/settings');
  const again = screen.getByRole('button', { name: 'Sign out' });
  expect(document.activeElement).toBe(again);
  fireEvent.click(again);
  expect(await screen.findByLabelText('Email')).toBeTruthy();
});

test('whoever is signed out already goes to sign in', async () => {
  const { location } = await open();
  server.use(
    http.delete('*/api/v1/auth/session', () => {
      state.signedIn = false;
      return problem(401, 'not-signed-in');
    }),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Sign out' }));
  await pass(100);
  expect(location()).toBe('/sign-in');
});

test('R8-Stop-Confirm: it asks first, and Enter alone stops nothing (R-38)', async () => {
  await open();
  stopButton().focus();
  fireEvent.click(stopButton());
  const dialog = within(screen.getByRole('dialog', { name: 'Stop all 46 agents?' }));
  for (const text of [
    'Every agent stops within a minute. Nothing is sent, spent, published or traded after that.',
    'The products, for customers. Billing.',
    'All work, calls, ads changes and paper trades',
    'One team at a time, by you',
  ]) {
    expect(dialog.getByText(text)).toBeTruthy();
  }
  // The keyboard does not start on the button that stops.
  expect(document.activeElement).toBe(dialog.getByRole('button', { name: 'Close' }));
  fireEvent.click(dialog.getByRole('button', { name: 'Keep them working' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(document.activeElement).toBe(stopButton());
  expect(state.asked).toEqual([]);
});

test('R8-Stopping: it tells how many stand still, until all do', async () => {
  await open();
  await confirm();
  expect(state.asked).toEqual([{ path: 'stop', body: { confirm: true } }]);
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(screen.getByRole('heading', { name: 'Stopping all agents' })).toBeTruthy();
  expect(screen.getByText('31 of 46')).toBeTruthy();
  expect(
    screen.getByText(
      'Each agent finishes the line it is writing, saves, and stops. This takes under a minute.',
    ),
  ).toBeTruthy();
  expect(stopButton().textContent.trim()).toBe('Stop all agents');
  expect(stopButton().hasAttribute('disabled')).toBe(true);
  expect(screen.queryByText(/are stopped/)).toBeNull();
  // Whoever uses the keyboard is where the page tells how far it is.
  expect(document.activeElement?.contains(screen.getByText('31 of 46'))).toBe(true);

  state.stop = stopped(43);
  await pass(1100);
  expect(screen.getByText('43 of 46')).toBeTruthy();
  state.stop = stopped(46);
  await pass(1100);
  expect(screen.getByText('All 46 agents are stopped')).toBeTruthy();
});

test('R8-Stopped: all stand still, and each team starts by itself', async () => {
  state.stop = stopped(46);
  await open();
  const banner = screen.getByRole('alert');
  expect(within(banner).getByText('All 46 agents are stopped')).toBeTruthy();
  expect(
    within(banner).getByText(
      'Stopped by you at 10:26. Nothing is sent, spent, published or traded. Products keep running for customers. Start teams again one by one.',
    ),
  ).toBeTruthy();
  expect(stopButton().textContent.trim()).toBe('All agents are stopped');
  expect(stopButton().hasAttribute('disabled')).toBe(true);
  expect(screen.getByText('Nothing starts by itself.')).toBeTruthy();
  expect(screen.getAllByRole('button', { name: /^Start again/ })).toHaveLength(4);
  expect(screen.getAllByText('5 agents. Stopped.')).toHaveLength(3);
  expect(screen.getByText('Seven more teams')).toBeTruthy();
  expect(screen.getByText('28 agents. Stopped.')).toBeTruthy();

  fireEvent.click(screen.getByRole('button', { name: 'Show' }));
  expect(screen.getAllByRole('button', { name: /^Start again/ })).toHaveLength(11);
  expect(document.activeElement).toBe(
    screen.getByRole('button', { name: 'Start again: Idea factory' }),
  );
});

test('one team starts, the others stand still, and everything can be stopped again', async () => {
  state.stop = stopped(46);
  await open();
  const invoices = screen.getByRole('button', { name: 'Start again: Invoice check' });
  invoices.focus();
  fireEvent.click(invoices);
  await pass(20);
  // One at a time.
  expect(
    screen.getByRole('button', { name: 'Start again: Late payments' }).hasAttribute('disabled'),
  ).toBe(true);
  await pass(200);
  // It names the stop that the owner saw, to the last digit.
  expect(state.asked).toEqual([{ path: 'team Invoice check', body: { stoppedAt: at1026 } }]);
  expect(screen.getByText('41 of 46 agents are stopped')).toBeTruthy();
  expect(screen.getByText('Stopped by you at 10:26. Start teams again one by one.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Start again: Invoice check' })).toBeNull();
  expect(document.activeElement).not.toBe(document.body);
  await confirm();
  expect(state.asked).toHaveLength(2);
  expect(screen.getByText('31 of 46')).toBeTruthy();
});

test('the last team that starts ends the stop', async () => {
  state.stop = stopped(
    5,
    sizes.map(([name]) => name).filter((name) => name !== 'Invoice check'),
  );
  await open();
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(200);
  expect(screen.queryByText(/are stopped/)).toBeNull();
  expect(screen.queryByRole('heading', { name: /Start again/ })).toBeNull();
  expect(stopButton().hasAttribute('disabled')).toBe(false);
});

test('a team that did not start says so', async () => {
  state.stop = stopped(46);
  await open();
  server.use(http.post('*/api/v1/teams/:id/start', () => problem(500, 'server-error')));
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(50);
  expect(
    screen.getByText('This team did not start. Check your connection, then try again.'),
  ).toBeTruthy();
  expect(screen.getByText('All 46 agents are stopped')).toBeTruthy();
  // The keyboard is where it can be tried again.
  expect(document.activeElement).toBe(
    screen.getByRole('button', { name: 'Start again: Invoice check' }),
  );
});

test('R8-Stop-Offline: the connection is lost while the agents stop', async () => {
  await open();
  await confirm();
  state.stop = stopped(43);
  await pass(1100);
  server.use(http.get('*/api/v1/stop-all', away), http.get('*/api/v1/settings', away));
  await pass(1100);
  expect(screen.getByText('Connection lost while stopping')).toBeTruthy();
  expect(
    screen.getByText(
      '43 of 46 agents confirmed. The stop is in force on the server, so the last 3 stop the moment they report in. Nothing can be started from here until the connection is back.',
    ),
  ).toBeTruthy();
  expect(screen.getByText('Waiting for the connection.')).toBeTruthy();
  for (const button of screen.getAllByRole('button', { name: /^(Start again|Show)/ })) {
    expect(button.hasAttribute('disabled')).toBe(true);
  }
  // The shell finds out too, and does not say it twice.
  await pass(31_000);
  expect(screen.getAllByText(/^Connection lost/)).toHaveLength(1);
  // Trying again does not press the stop again.
  server.use(
    http.get('*/api/v1/stop-all', () => HttpResponse.json(stopped(46))),
    http.get('*/api/v1/settings', () => HttpResponse.json(state.settings)),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await pass(50);
  expect(screen.getByText('All 46 agents are stopped')).toBeTruthy();
  expect(screen.getByText('Nothing starts by itself.')).toBeTruthy();
  expect(state.asked).toHaveLength(1);
});

const notConfirmed =
  'The server did not confirm the stop, so agents may still be working. Check your connection, then try again.';

test('R-09: a stop without an answer never looks like one that holds', async () => {
  await open();
  server.use(http.post('*/api/v1/stop-all', away, { once: true }));
  await confirm();
  expect(screen.getByText('The stop is not confirmed')).toBeTruthy();
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  expect(screen.queryByText(/in force/)).toBeNull();
  expect(stopButton().hasAttribute('disabled')).toBe(false);
  // It stays there, also when the server answers other questions.
  await pass(31_000);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await pass(50);
  expect(state.asked).toEqual([{ path: 'stop', body: { confirm: true } }]);
  expect(screen.getByText('31 of 46')).toBeTruthy();
  expect(screen.queryByText(notConfirmed)).toBeNull();
});

test('R-09: a stop that gets no answer at all is told after 10 seconds', async () => {
  await open();
  const never = () => new Promise<Response>(() => undefined);
  server.use(
    http.post('*/api/v1/stop-all', never),
    http.get('*/api/v1/stop-all', never),
    http.get('*/api/v1/settings', never),
  );
  await confirm();
  expect(screen.getByRole('heading', { name: 'Stopping all agents' })).toBeTruthy();
  // It is pressed once, and nobody leaves before it is known.
  expect(stopButton().hasAttribute('disabled')).toBe(true);
  expect(screen.getByRole('button', { name: 'Sign out' }).hasAttribute('disabled')).toBe(true);
  await pass(9_000);
  expect(screen.queryByText(notConfirmed)).toBeNull();
  await pass(1100);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  expect(screen.queryByText('Stopping all agents')).toBeNull();
  expect(stopButton().hasAttribute('disabled')).toBe(false);
});

test('R-09: a stop that fails is told on every page, and after a reload', async () => {
  const { follow, location } = await open();
  server.use(
    http.post(
      '*/api/v1/stop-all',
      async () => {
        await delay(500);
        return away();
      },
      { once: true },
    ),
  );
  await confirm();
  act(() => {
    follow('/overview');
  });
  await pass(50);
  act(() => {
    follow('/settings');
  });
  await pass(50);
  // It still goes on.
  expect(screen.getByRole('heading', { name: 'Stopping all agents' })).toBeTruthy();
  act(() => {
    follow('/overview');
  });
  await pass(1000);
  expect(screen.getByRole('heading', { level: 1, name: 'Overview' })).toBeTruthy();
  expect(screen.getByText(notConfirmed)).toBeTruthy();

  cleanup();
  const again = renderAt('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
  await pass(50);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await pass(50);
  // Where it tells how far it is.
  expect(again.location()).toBe('/settings');
  expect(screen.getByText('31 of 46')).toBeTruthy();
  expect(screen.queryByText(notConfirmed)).toBeNull();
  expect(location()).toBe('/overview');
});

test.each(['/overview', '/inbox', '/inbox/one-question', '/memory'])(
  'R-09: %s tells about a stop that is not confirmed',
  async (address) => {
    window.localStorage.setItem('stop-not-confirmed', '0');
    renderAt(address);
    expect(await screen.findByText('The stop is not confirmed')).toBeTruthy();
  },
);

test('R-09: a stop that is not confirmed goes when it holds, or when the owner lets it be', async () => {
  await open();
  server.use(http.post('*/api/v1/stop-all', away));
  await confirm();
  fireEvent.click(screen.getByRole('button', { name: 'Hide this' }));
  expect(screen.queryByText(notConfirmed)).toBeNull();
  await confirm();
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  // It arrived late.
  state.stop = stopped(46);
  await pass(5100);
  expect(screen.queryByText(notConfirmed)).toBeNull();
  // It does not come back when they work again.
  state.stop = working();
  cleanup();
  renderAt('/settings');
  await pass(50);
  expect(screen.getByRole('heading', { name: 'Emergency stop' })).toBeTruthy();
  expect(screen.queryByText(notConfirmed)).toBeNull();
});

test('R-09: a stop that holds only some teams does not confirm the one that was pressed', async () => {
  // Another tab stopped them, and started one team again. This page has not heard of it.
  await open();
  state.stop = stopped(41, ['Invoice check']);
  server.use(http.post('*/api/v1/stop-all', away));
  await confirm();
  await pass(5100);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  expect(screen.getByText('41 of 46 agents are stopped')).toBeTruthy();
  // Neither does it after a reload and another try.
  cleanup();
  renderAt('/inbox');
  fireEvent.click(await screen.findByRole('button', { name: 'Try again' }));
  await pass(5100);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
});

test('R-09: an answer to a question from before the stop does not confirm it', async () => {
  state.stop = stopped(41, ['Invoice check']);
  await open();
  server.use(
    http.get('*/api/v1/stop-all', async () => {
      await delay(2000);
      return HttpResponse.json(stopped(46));
    }),
    http.post('*/api/v1/stop-all', async () => {
      await delay(4000);
      return away();
    }),
  );
  await pass(30_100);
  await confirm();
  server.use(http.get('*/api/v1/stop-all', away));
  await pass(4100);
  await pass(100);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
});

test('R-09: another tab tells about it too, and a damaged note still counts', async () => {
  await open();
  window.localStorage.setItem('stop-not-confirmed', 'something else');
  act(() => {
    window.dispatchEvent(new StorageEvent('storage'));
  });
  expect(screen.getByText(notConfirmed)).toBeTruthy();
});

test('R-09: the stop is sent and told also when the browser keeps nothing', async () => {
  await open();
  server.use(http.post('*/api/v1/stop-all', away, { once: true }));
  const full = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
    throw new DOMException('full', 'QuotaExceededError');
  });
  await confirm();
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await pass(50);
  expect(screen.getByText('31 of 46')).toBeTruthy();
  expect(screen.queryByText(notConfirmed)).toBeNull();
  full.mockRestore();
});

test('R-09: whoever comes back to the page does not read an old state', async () => {
  state.stop = stopped(46);
  const { follow } = await open();
  act(() => {
    follow('/overview');
  });
  await pass(50);
  await pass(60_000);
  server.use(http.get('*/api/v1/stop-all', () => new Promise<Response>(() => undefined)));
  act(() => {
    follow('/settings');
  });
  await pass(1000);
  expect(screen.queryByText(/agents are stopped/)).toBeNull();
  expect(stopButton().hasAttribute('disabled')).toBe(false);
});

test('a start that failed is not told to whoever comes back later', async () => {
  state.stop = stopped(46);
  const { follow } = await open();
  server.use(http.post('*/api/v1/teams/:id/start', () => problem(500, 'server-error')));
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(200);
  expect(screen.getByText(/^This team did not start/)).toBeTruthy();
  act(() => {
    follow('/overview');
  });
  await pass(50);
  act(() => {
    follow('/settings');
  });
  await pass(50);
  expect(screen.getByText('All 46 agents are stopped')).toBeTruthy();
  expect(screen.queryByText(/^This team did not start/)).toBeNull();
});

test('R-09: a start that nobody knows about is not forgotten on another page', async () => {
  state.stop = stopped(46);
  const { follow } = await open();
  server.use(http.post('*/api/v1/teams/:id/start', away), http.get('*/api/v1/stop-all', away));
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(100);
  act(() => {
    follow('/overview');
  });
  await pass(50);
  act(() => {
    follow('/settings');
  });
  await pass(50);
  expect(screen.getByText(/^The server did not confirm the start/)).toBeTruthy();
  expect(screen.queryByText(/agents are stopped/)).toBeNull();
});

test('R-09: everything can be stopped while a team starts', async () => {
  state.stop = stopped(46);
  await open();
  const never = () => new Promise<Response>(() => undefined);
  server.use(http.post('*/api/v1/teams/:id/start', never), http.get('*/api/v1/stop-all', never));
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(50);
  expect(stopButton().hasAttribute('disabled')).toBe(false);
  // And 10 seconds later it says that nobody knows.
  await pass(10_100);
  expect(screen.getByText(/^The server did not confirm the start/)).toBeTruthy();
});

test('whoever is signed out hears it at the next press or answer', async () => {
  state.stop = stopped(46);
  const first = await open();
  state.signedIn = false;
  server.use(http.post('*/api/v1/teams/:id/start', () => problem(401, 'not-signed-in')));
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(200);
  expect(first.location()).toBe('/sign-in');

  // While they stop, the page asks about the agents each second and the shell asks later.
  cleanup();
  state.signedIn = true;
  state.stop = stopped(31);
  const second = await open();
  state.signedIn = false;
  await pass(1100);
  await pass(100);
  expect(second.location()).toBe('/sign-in');
});

test('R-09: whoever is signed out while they stop reads it after they sign in', async () => {
  const { location } = await open();
  state.signedIn = false;
  server.use(http.post('*/api/v1/stop-all', () => problem(401, 'not-signed-in')));
  await confirm();
  expect(location()).toBe('/sign-in');
  cleanup();
  state.signedIn = true;
  renderAt('/overview');
  expect(await screen.findByText(notConfirmed)).toBeTruthy();
});

test('an answer from before the stop does not confirm it', async () => {
  // The page knows an older stop, of which one team works again.
  state.stop = stopped(41, ['Invoice check']);
  await open();
  server.use(http.post('*/api/v1/stop-all', away));
  await confirm();
  await pass(5100);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
});

test('R-09: a start without an answer does not leave the page saying that all stand still', async () => {
  state.stop = stopped(46);
  await open();
  server.use(
    http.post('*/api/v1/teams/:id/start', away),
    http.get('*/api/v1/stop-all', away),
    http.get('*/api/v1/settings', away),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  for (const wait of [100, 31_000]) {
    await pass(wait);
    expect(screen.queryByText(/agents are stopped/)).toBeNull();
    expect(screen.queryByText(/did not start/)).toBeNull();
    // Two of the three teams that have five agents.
    expect(screen.getAllByText('5 agents. Stopped.')).toHaveLength(2);
    expect(
      screen.getByText(
        'The server did not confirm the start, so this team may be working. Check your connection, then try again.',
      ),
    ).toBeTruthy();
    expect(stopButton().textContent.trim()).toBe('Stop all agents');
    expect(stopButton().hasAttribute('disabled')).toBe(false);
  }
});

test('R-09: an old state of the stop shows its age, and never takes the button away', async () => {
  state.stop = stopped(46);
  await open();
  // Another tab starts every team, and only this question fails.
  server.use(http.get('*/api/v1/stop-all', () => problem(500, 'server-error')));
  await pass(31_000);
  expect(screen.getByText('Connection lost')).toBeTruthy();
  expect(screen.getByText('Showing what we knew at 10:26.')).toBeTruthy();
  expect(stopButton().textContent.trim()).toBe('Stop all agents');
  expect(stopButton().hasAttribute('disabled')).toBe(false);
  state.stop = working();
  server.use(http.get('*/api/v1/stop-all', () => HttpResponse.json(state.stop)));
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await pass(50);
  expect(screen.queryByText(/stopped/)).toBeNull();
  expect(screen.queryByText('Connection lost')).toBeNull();
});

test('the page says when nobody told it about the agents', async () => {
  server.use(http.get('*/api/v1/stop-all', () => problem(500, 'server-error')));
  await open();
  expect(
    screen.getByText(
      'The server did not say whether agents are stopped. Check your connection, then try again.',
    ),
  ).toBeTruthy();
  expect(screen.getAllByText('Connection lost')).toHaveLength(1);
  expect(stopButton().hasAttribute('disabled')).toBe(false);
});

test('a page that knows nothing about the agents says it once, also while it asks again', async () => {
  let asked = 0;
  server.use(
    http.get('*/api/v1/stop-all', async () => {
      asked += 1;
      if (asked > 1) await delay(5000);
      return away();
    }),
  );
  renderAt('/settings');
  fireEvent.click(await screen.findByRole('button', { name: 'Try again' }));
  await waitFor(() => {
    expect(asked).toBe(2);
  });
  await pass(100);
  expect(screen.getAllByText('Connection lost')).toHaveLength(1);
  expect(screen.getByText(/did not say whether agents are stopped/)).toBeTruthy();
});

test('R-09: the button works as soon as the shell hears nothing', async () => {
  state.stop = stopped(46);
  await open();
  server.use(http.get('*/api/v1/settings', away));
  await pass(31_000);
  expect(screen.getByText('Connection lost')).toBeTruthy();
  expect(stopButton().hasAttribute('disabled')).toBe(false);

  // What the page knew before the stop does not confirm it.
  server.use(http.post('*/api/v1/stop-all', away), http.get('*/api/v1/stop-all', away));
  await confirm();
  await pass(5100);
  expect(screen.getByText(notConfirmed)).toBeTruthy();
  // They never worked, as the server says now.
  server.use(http.get('*/api/v1/stop-all', () => HttpResponse.json(state.stop)));
  await pass(5100);
  expect(screen.queryByText(notConfirmed)).toBeNull();
});

test('a stop that holds shows that the connection is back', async () => {
  await open();
  let gone = true;
  server.use(
    http.get('*/api/v1/settings', () => (gone ? away() : HttpResponse.json(state.settings))),
  );
  await pass(31_000);
  expect(screen.getByText('Connection lost')).toBeTruthy();
  gone = false;
  await confirm();
  await pass(50);
  expect(screen.queryByText('Connection lost')).toBeNull();
  expect(screen.queryByText('Connection lost while stopping')).toBeNull();
});

test('a start that a newer stop overtook does not look like a team that works', async () => {
  state.stop = stopped(46);
  await open();
  server.use(
    http.post('*/api/v1/teams/:id/start', () => {
      const answer = stopped(41, ['Invoice check']);
      // Pressed in another tab right after it.
      state.stop = { ...stopped(46), stoppedAt: '2026-12-25T08:27:00Z' };
      return HttpResponse.json(answer);
    }),
  );
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(200);
  expect(screen.getByText('All 46 agents are stopped')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Start again: Invoice check' })).toBeTruthy();
});

test('R-09: a stop that arrived without its answer is told as soon as the server says so', async () => {
  await open();
  server.use(
    http.post('*/api/v1/stop-all', () => {
      state.stop = stopped(46);
      return HttpResponse.error();
    }),
  );
  await confirm();
  expect(screen.getByText('All 46 agents are stopped')).toBeTruthy();
  expect(screen.queryByText(notConfirmed)).toBeNull();
  // From here on it is a stop like any other.
  fireEvent.click(screen.getByRole('button', { name: 'Start again: Invoice check' }));
  await pass(200);
  expect(screen.getByText('41 of 46 agents are stopped')).toBeTruthy();
  expect(screen.queryByText(notConfirmed)).toBeNull();
});

test('R-09: the button works before the server said anything about the agents', async () => {
  server.use(http.get('*/api/v1/stop-all', () => delay('infinite')));
  await open();
  fireEvent.click(stopButton());
  const dialog = within(screen.getByRole('dialog', { name: 'Stop all agents?' }));
  fireEvent.click(dialog.getByRole('button', { name: 'Stop all agents' }));
  await pass(50);
  expect(screen.getByText('31 of 46')).toBeTruthy();
});

test('an older answer does not hide the stop', async () => {
  await open();
  server.use(
    http.get('*/api/v1/stop-all', async () => {
      const before = working();
      await delay(3000);
      return HttpResponse.json(before);
    }),
  );
  // The page asks at 30 seconds, and the stop is pressed before it hears the answer.
  await pass(30_500);
  await confirm();
  expect(screen.getByText('31 of 46')).toBeTruthy();
  await pass(3200);
  expect(screen.queryByText('31 of 46')).toBeTruthy();
});

test('a stop of another day says which day', async () => {
  vi.setSystemTime(new Date('2026-12-27T09:00:00+02:00'));
  state.stop = stopped(46);
  await open();
  expect(screen.getByText(/^Stopped by you on Friday 25 December at 10:26\./)).toBeTruthy();
});
