import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, expect, test, vi } from 'vitest';

import { renderAt } from '../testing/render';
import { fakeServer, problem } from '../testing/server';
import { menu } from './menu';

const { server, state } = fakeServer();
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const away = () => HttpResponse.error();
const menuButton = (name: string) =>
  within(screen.getByRole('navigation', { name: 'Main' })).getByRole('button', { name });
const look = () => document.querySelector<HTMLElement>('.go')?.dataset.theme ?? 'light';

test('R-40: the menu is the one in the frames, in this order', () => {
  expect(menu.map(({ id, icon, label, path }) => [id, icon, label, path])).toEqual([
    ['overview', 'overview', 'Overview', '/overview'],
    ['map', 'map', 'Map', '/map'],
    ['inbox', 'inbox', 'Inbox', '/inbox'],
    ['calendar', 'calendar', 'Calendar', '/calendar'],
    ['private', 'private', 'Private', '/private'],
    ['ideas', 'ideas', 'Ideas', '/ideas'],
    ['lab', 'lab', 'R&D', '/lab'],
    ['trading', 'trading', 'Trading', '/trading'],
    ['money', 'money', 'Finances', '/finances'],
    ['memory', 'memory', 'Memory', '/memory'],
    ['world', 'world', 'World map', '/world'],
  ]);
});

test.each([
  ['Overview', '/overview', 'Overview'],
  ['Map', '/map', 'Map'],
  ['Inbox', '/inbox', 'Inbox'],
  ['Calendar', '/calendar', 'Calendar'],
  ['Private', '/private', 'Private'],
  ['Ideas', '/ideas', 'Idea factory'],
  ['R&D', '/lab', 'R&D lab'],
  ['Trading', '/trading', 'Trading'],
  ['Finances', '/finances', 'Finances'],
  ['Memory', '/memory', 'Memory'],
  ['World map', '/world', 'World map'],
  ['Settings', '/settings', 'Settings'],
])('%s opens %s, which says that it is not built yet', async (label, path, title) => {
  const { location } = renderAt(label === 'Overview' ? '/map' : '/overview');
  await screen.findByRole('navigation', { name: 'Main' });
  fireEvent.click(menuButton(label));
  expect(await screen.findByRole('heading', { level: 1, name: title })).toBeTruthy();
  expect(location()).toBe(path);
  expect(menuButton(label).getAttribute('aria-current')).toBe('page');
  expect(document.querySelectorAll('[aria-current]')).toHaveLength(1);
  expect(document.title).toBe(`${title} | Growth OS`);
  expect(screen.getByRole('heading', { name: 'Not built yet' })).toBeTruthy();
  expect(screen.getByText('This page comes in a later phase.')).toBeTruthy();
});

test.each(['/', '/nothing-here', '/inbox/of/someone'])(
  'F21: %s opens Overview',
  async (address) => {
    const { location } = renderAt(address);
    expect(await screen.findByRole('heading', { level: 1, name: 'Overview' })).toBeTruthy();
    expect(location()).toBe('/overview');
  },
);

test('F21: there is no way to sign out yet', async () => {
  renderAt('/settings');
  await screen.findByRole('heading', { level: 1, name: 'Settings' });
  expect(screen.queryByText(/sign out/i)).toBeNull();
});

test('night works at once, is kept by the server, and goes back to day', async () => {
  renderAt('/overview');
  await screen.findByRole('navigation', { name: 'Main' });
  expect(look()).toBe('light');
  server.use(
    http.patch(
      '*/api/v1/settings',
      async () => {
        await delay(200);
        state.settings = { ...state.settings, look: 'night' };
        return HttpResponse.json(state.settings);
      },
      { once: true },
    ),
  );
  fireEvent.click(menuButton('Night'));
  await waitFor(() => {
    expect(look()).toBe('dark');
  });
  expect(state.settings.look).toBe('day');
  await waitFor(() => {
    expect(state.settings.look).toBe('night');
  });
  fireEvent.click(menuButton('Day'));
  await waitFor(() => {
    expect(state.settings.look).toBe('day');
  });
  expect(look()).toBe('light');
});

test('the look of the last visit is there from the start', async () => {
  state.settings = { ...state.settings, look: 'night' };
  renderAt('/overview');
  await screen.findByRole('heading', { level: 1, name: 'Overview' });
  expect(look()).toBe('dark');
});

test.each([
  [true, 'dark', 'Day', 'day'],
  [false, 'light', 'Night', 'night'],
])('auto follows the device, dark %s', async (dark, shown, button, chosen) => {
  const list = { matches: dark, addEventListener: vi.fn(), removeEventListener: vi.fn() };
  vi.stubGlobal('matchMedia', () => list);
  state.settings = { ...state.settings, look: 'auto' };
  renderAt('/overview');
  await screen.findByRole('heading', { level: 1, name: 'Overview' });
  expect(look()).toBe(shown);
  fireEvent.click(menuButton(button));
  await waitFor(() => {
    expect(state.settings.look).toBe(chosen);
  });
});

test('a look that could not be kept goes back, and the page says why', async () => {
  renderAt('/overview');
  await screen.findByRole('navigation', { name: 'Main' });
  server.use(http.patch('*/api/v1/settings', away));
  fireEvent.click(menuButton('Night'));
  expect(await screen.findByText('Connection lost')).toBeTruthy();
  await waitFor(() => {
    expect(look()).toBe('light');
  });
});

test('R1-Overview-Offline: a lost connection shows by itself, with the time of what is there', async () => {
  vi.useFakeTimers({ now: new Date(2026, 11, 25, 10, 12), shouldAdvanceTime: true });
  renderAt('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
  expect(screen.queryByRole('status')).toBeNull();

  server.use(http.get('*/api/v1/settings', away));
  await vi.advanceTimersByTimeAsync(31_000);
  const banner = await screen.findByRole('status');
  expect(within(banner).getByText('Connection lost')).toBeTruthy();
  // Without the promise that answers are sent later (F21).
  expect(within(banner).getByText('Showing what we knew at 10:12.')).toBeTruthy();
  // The menu still works.
  fireEvent.click(menuButton('Memory'));
  expect(await screen.findByRole('heading', { level: 1, name: 'Memory' })).toBeTruthy();
  expect(screen.getByRole('status')).toBeTruthy();

  server.resetHandlers();
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await waitFor(() => {
    expect(screen.queryByRole('status')).toBeNull();
  });
});

test('a session that ended sends the owner to sign in', async () => {
  vi.useFakeTimers({ now: new Date(2026, 11, 25, 10, 12), shouldAdvanceTime: true });
  const { location } = renderAt('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
  state.signedIn = false;
  await vi.advanceTimersByTimeAsync(31_000);
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  expect(location()).toBe('/sign-in');
});

test('someone who is not signed in never sees a page of the owner', async () => {
  state.signedIn = false;
  renderAt('/private');
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  expect(screen.queryByRole('navigation')).toBeNull();
});

test('R1-Overview-Loading: a slow server leaves no empty page', async () => {
  server.use(
    http.get('*/api/v1/settings', async () => {
      await delay(1200);
      return HttpResponse.json(state.settings);
    }),
  );
  renderAt('/memory');
  expect(await screen.findByRole('heading', { level: 1, name: 'Memory' })).toBeTruthy();
  expect(screen.queryByText('Not built yet')).toBeNull();
  expect(document.querySelector('.go-skel')).toBeTruthy();
  expect(await screen.findByText('Not built yet', {}, { timeout: 3000 })).toBeTruthy();
});

test('a server that fails at the start is no lost page', async () => {
  server.use(http.get('*/api/v1/settings', () => problem(500, 'server-error'), { once: true }));
  renderAt('/overview');
  fireEvent.click(await screen.findByRole('button', { name: 'Try again' }));
  expect(await screen.findByRole('heading', { level: 1, name: 'Overview' })).toBeTruthy();
});
