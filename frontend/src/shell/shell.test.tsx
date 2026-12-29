import { onlineManager } from '@tanstack/react-query';
import { createMemoryHistory, RouterProvider } from '@tanstack/react-router';
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, expect, test, vi } from 'vitest';

import { makeRouter } from '../router';
import { agents } from '../testing/agents';
import { mouse } from '../testing/mouse';
import { answering } from '../testing/questions';
import { renderAt } from '../testing/render';
import { fakeServer, problem } from '../testing/server';
import { tasks } from '../testing/tasks';
import { menu } from './menu';

const fake = fakeServer();
const { server, state } = fake;
afterEach(() => {
  vi.useRealTimers();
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
  ['Calendar', '/calendar', 'Calendar'],
  ['Private', '/private', 'Private'],
  ['Ideas', '/ideas', 'Idea factory'],
  ['R&D', '/lab', 'R&D lab'],
  ['Trading', '/trading', 'Trading'],
  ['Finances', '/finances', 'Finances'],
  ['Memory', '/memory', 'Memory'],
  ['World map', '/world', 'World map'],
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

test('"Follow the sun" turns to night when the sun sets, while the page is open', async () => {
  // The sun sets in Helsinki at 15:15 that day.
  vi.useFakeTimers({ now: new Date('2026-12-25T15:05:00+02:00'), shouldAdvanceTime: true });
  state.settings = { ...state.settings, look: 'auto' };
  renderAt('/overview');
  await screen.findByRole('heading', { level: 1, name: 'Overview' });
  expect(look()).toBe('light');
  await pass(20 * 60_000);
  expect(look()).toBe('dark');
  fireEvent.click(menuButton('Day'));
  await waitFor(() => {
    expect(state.settings.look).toBe('day');
  });
  expect(look()).toBe('light');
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
  vi.useFakeTimers({ now: new Date('2026-12-25T10:12:00+02:00'), shouldAdvanceTime: true });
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
  vi.useFakeTimers({ now: new Date('2026-12-25T10:12:00+02:00'), shouldAdvanceTime: true });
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

/** A server that takes its time. `first` is how long the first answer takes, and so on. */
function slowly(method: 'get' | 'patch', ...times: number[]) {
  server.use(
    http[method]('*/api/v1/settings', async ({ request }) => {
      const change = method === 'patch' ? ((await request.json()) as { look: 'day' }) : {};
      const before = state.settings;
      await delay(times.shift() ?? 0);
      // What a slow read says is what was true when it was asked.
      if (method === 'get') return HttpResponse.json(before);
      state.settings = { ...state.settings, ...change };
      return HttpResponse.json(state.settings);
    }),
  );
}

async function openInbox() {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:12:00+02:00'), shouldAdvanceTime: true });
  const app = renderAt('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
  return app;
}
const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));

/** Opens a page of a server that takes three seconds, and looks at it after half a second. */
async function openSlowly(address: string) {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:12:00+02:00'), shouldAdvanceTime: true });
  slowly('get', 3000);
  renderAt(address);
  await pass(500);
  expect(document.querySelector('.go-skel')).toBeTruthy();
}

test('R1-Overview-Loading: a slow server leaves no empty page, and the menu works', async () => {
  await openSlowly('/memory');
  expect(screen.getByRole('heading', { level: 1, name: 'Memory' })).toBeTruthy();
  expect(screen.queryByText('Not built yet')).toBeNull();
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  const night = menuButton('Night');
  night.focus();
  fireEvent.click(night);
  expect(look()).toBe('dark');
  await pass(4000);
  expect(screen.getByText('Not built yet')).toBeTruthy();
  // The menu is still the same one, so nothing that was pressed or focused is lost.
  expect(document.activeElement).toBe(night);
  expect(state.settings.look).toBe('night');
  expect(look()).toBe('dark');
});

test('someone who had the night sees no day while the page loads', async () => {
  state.settings = { ...state.settings, look: 'night' };
  renderAt('/memory');
  await screen.findByText('Not built yet');
  cleanup();
  await openSlowly('/memory');
  expect(look()).toBe('dark');
});

test.each([
  ['before the change is kept', 500, 3000],
  ['after the change is kept', 3000, 2000],
])('an old answer that comes %s does not undo it', async (_, answer, change) => {
  await openInbox();
  slowly('get', answer);
  slowly('patch', change);
  await pass(29_000);
  fireEvent.click(menuButton('Night'));
  // The page asks at 30 seconds, while the change is on its way, and hears the old look.
  for (let second = 0; second < 6; second += 1) {
    await pass(1000);
    expect(look()).toBe('dark');
  }
  expect(state.settings.look).toBe('night');
});

test('two changes in a row arrive in that order, also when the first is slow', async () => {
  await openInbox();
  slowly('patch', 2000, 1000);
  fireEvent.click(menuButton('Night'));
  await pass(50);
  fireEvent.click(menuButton('Day'));
  // The first one is kept in between, and the page does not flicker.
  const kept = new Set<string>();
  for (let step = 0; step < 16; step += 1) {
    expect(look()).toBe('light');
    kept.add(state.settings.look);
    await pass(250);
  }
  expect([...kept]).toEqual(['day', 'night']);
  expect(state.settings.look).toBe('day');
  expect(look()).toBe('light');
});

test('two changes that both fail leave the look that the server has', async () => {
  await openInbox();
  server.use(http.patch('*/api/v1/settings', away));
  fireEvent.click(menuButton('Night'));
  fireEvent.click(menuButton('Day'));
  await pass(500);
  expect(look()).toBe('light');
  expect(menuButton('Night')).toBeTruthy();
});

test('the banner goes when the server answers again, whatever failed', async () => {
  await openInbox();
  server.use(http.patch('*/api/v1/settings', away, { once: true }));
  fireEvent.click(menuButton('Night'));
  expect(await screen.findByRole('status')).toBeTruthy();
  await pass(31_000);
  expect(screen.queryByRole('status')).toBeNull();
});

test('a failed change does not make old things look new', async () => {
  await openInbox();
  server.use(http.get('*/api/v1/settings', away), http.patch('*/api/v1/settings', away));
  await pass(10 * 60_000);
  fireEvent.click(menuButton('Night'));
  await pass(500);
  expect(screen.getByText('Showing what we knew at 10:12.')).toBeTruthy();
});

test('"Try again" keeps the focus while it fails, and gives it to the page when it works', async () => {
  await openInbox();
  server.use(http.patch('*/api/v1/settings', away, { once: true }));
  fireEvent.click(menuButton('Night'));
  const again = await screen.findByRole('button', { name: 'Try again' });
  again.focus();
  server.use(
    http.get('*/api/v1/settings', async () => {
      await delay(500);
      return HttpResponse.error();
    }),
  );
  fireEvent.click(again);
  await pass(1000);
  expect(document.activeElement).toBe(again);

  server.resetHandlers();
  fireEvent.click(again);
  await waitFor(() => {
    expect(screen.queryByRole('status')).toBeNull();
  });
  expect(document.activeElement).toBe(screen.getByRole('main', { name: 'Inbox' }));
});

test('a server that never answers is a lost connection too', async () => {
  await openInbox();
  server.use(http.get('*/api/v1/settings', () => delay('infinite')));
  await pass(45_000);
  expect(screen.getByRole('status')).toBeTruthy();
});

test('a device without a network says so, and does not wait for one', async () => {
  await openInbox();
  onlineManager.setOnline(false);
  try {
    server.use(http.get('*/api/v1/settings', away), http.patch('*/api/v1/settings', away));
    fireEvent.click(menuButton('Night'));
    expect(await screen.findByRole('status')).toBeTruthy();
    expect(look()).toBe('light');
  } finally {
    onlineManager.setOnline(true);
  }
});

test('whoever signs in next gets nothing of the one before', async () => {
  state.settings = { ...state.settings, look: 'night' };
  const { follow } = await openInbox();
  expect(look()).toBe('dark');
  state.signedIn = false;
  await pass(31_000);
  await screen.findByLabelText('Email');
  state.settings = { ...state.settings, look: 'day' };
  follow(`/sign-in#${'a1'.repeat(32)}`);
  const open = await screen.findByRole('button', { name: 'Open the city' });
  slowly('get', 3000);
  fireEvent.click(open);
  // The page waits for an answer to this one, and shows nothing that it knew before.
  await pass(500);
  expect(document.querySelector('.go-skel')).toBeTruthy();
  expect(screen.queryByText('Your city is empty')).toBeNull();
  expect(look()).toBe('light');
  await pass(3000);
  // The page asks its own questions once it is known who is here.
  await screen.findByText('Your city is empty');
  expect(look()).toBe('light');
});

test('a session that ended is noticed at the next change', async () => {
  const { location } = renderAt('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
  state.signedIn = false;
  server.use(http.patch('*/api/v1/settings', () => problem(401, 'not-signed-in')));
  fireEvent.click(menuButton('Night'));
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  expect(location()).toBe('/sign-in');
});

test.each(['/inbox/', '/Inbox'])(
  '%s is the inbox, also in the menu and the tab',
  async (address) => {
    renderAt(address);
    await screen.findByRole('heading', { level: 1, name: 'Inbox' });
    expect(menuButton('Inbox').getAttribute('aria-current')).toBe('page');
    expect(document.title).toBe('Inbox | Growth OS');
  },
);

test('opening a page asks the server once, and going to another one not at all', async () => {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:12:00+02:00'), shouldAdvanceTime: true });
  let asked = 0;
  server.use(
    http.get('*/api/v1/settings', () => {
      asked += 1;
      return HttpResponse.json(state.settings);
    }),
  );
  renderAt('/calendar');
  await pass(5000);
  expect(screen.getByText('Not built yet')).toBeTruthy();
  expect(asked).toBe(1);
  fireEvent.click(menuButton('Memory'));
  await pass(5000);
  expect(asked).toBe(1);
  // And then again, thirty seconds after the answer. That came in the first five of the ten so far.
  await pass(31_000);
  expect(asked).toBe(2);
});

// The menu appears after 300 ms, so this looks at failures just before, at and after that moment.
test.each([0, 200, 290, 299, 300, 301, 310, 500])(
  'a server that fails after %i ms is asked once',
  async (time) => {
    vi.useFakeTimers({ now: new Date('2026-12-25T10:12:00+02:00'), shouldAdvanceTime: true });
    let asked = 0;
    server.use(
      http.get('*/api/v1/settings', async () => {
        asked += 1;
        await delay(time);
        return HttpResponse.error();
      }),
    );
    renderAt('/overview');
    await pass(3000);
    await screen.findByRole('button', { name: 'Try again' });
    expect(asked).toBe(1);
  },
);

test('without a network the page asks all the same, and says that it is lost', async () => {
  await openInbox();
  onlineManager.setOnline(false);
  try {
    server.use(http.get('*/api/v1/settings', away));
    await pass(31_000);
    expect(screen.getByRole('status')).toBeTruthy();
  } finally {
    onlineManager.setOnline(true);
  }
});

test('a server that fails at the start is no lost page', async () => {
  server.use(http.get('*/api/v1/settings', () => problem(500, 'server-error'), { once: true }));
  renderAt('/overview');
  fireEvent.click(await screen.findByRole('button', { name: 'Try again' }));
  expect(await screen.findByRole('heading', { level: 1, name: 'Overview' })).toBeTruthy();
});

test('a page that is loaded again begins at the menu, and a link inside leads into the page', async () => {
  const history = createMemoryHistory({ initialEntries: ['/map', '/overview'], initialIndex: 1 });
  render(<RouterProvider router={makeRouter(history)} />);
  await screen.findByText('Your city is empty');
  // The browser can go back from here, but nobody pressed anything on this page yet.
  expect(document.activeElement).toBe(document.body);
  act(() => {
    history.push('/memory');
  });
  await screen.findByRole('heading', { level: 1, name: 'Memory' });
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('main'));
  });
});

test('the switch in the menu takes every press', async () => {
  await openInbox();
  mouse(menuButton('Night'), [100, 880]);
  await pass(100);
  expect(look()).toBe('dark');
  mouse(menuButton('Day'), [100, 880]);
  await pass(100);
  expect(look()).toBe('light');
});

test.each([
  ['/overview', /Waiting for you/],
  ['/map', /Idea factory/],
  ['/inbox', /Raise the ad budget/],
  ['/inbox/ad-budget', /Raise the ad budget/],
  ['/agents', /The owner/],
  ['/agent/clara', /What Clara may do/],
  ['/task/pdf-import', /Steps taken/],
  ['/settings', /Emergency stop/],
])('R-17: %s says from when it is after 15 minutes, and blames nothing', async (path, seen) => {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:15:00+02:00'), shouldAdvanceTime: true });
  answering(fake);
  state.agent = agents.working;
  state.task = tasks.running;
  renderAt(path);
  await screen.findAllByText(seen);
  await pass(300);
  // The computer sleeps, and what is asked then has no answer yet.
  server.use(http.get('*/api/v1/*', () => new Promise<Response>(() => undefined)));
  server.use(http.get('*/api/v1/*/:id', () => new Promise<Response>(() => undefined)));
  vi.setSystemTime(new Date('2026-12-25T10:29:50+02:00'));
  await pass(5000);
  expect(screen.queryByText(/Showing what we knew/)).toBeNull();
  vi.setSystemTime(new Date('2026-12-25T10:31:00+02:00'));
  await pass(5000);
  screen.getByText('Showing what we knew at 10:15.');
  expect(screen.queryByText('Connection lost')).toBeNull();

  // As soon as an answer comes, that is over.
  server.resetHandlers();
  answering(fake);
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await waitFor(() => {
    expect(screen.queryByText(/Showing what we knew/)).toBeNull();
  });
});
