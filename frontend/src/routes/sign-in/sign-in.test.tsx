import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import { afterAll, afterEach, beforeAll, expect, test } from 'vitest';

import type { components } from '../../api/schema';
import { renderAt } from '../../testing/render';

type Problem = components['schemas']['Problem'];

/** What the server was asked, in order. */
let asked: { path: string; body: unknown }[] = [];
let signedIn = false;

function problem(status: number, type: Problem['type']) {
  // The words are not used: the page has its own. A test would show it if they were.
  const body: Problem = { type, title: 'The server said', action: 'something else' };
  return HttpResponse.json(body, { status });
}

const server = setupServer(
  http.get('*/api/v1/settings', () =>
    signedIn ? HttpResponse.json({ look: 'day', language: 'en' }) : problem(401, 'not-signed-in'),
  ),
  http.post('*/api/v1/auth/link', async ({ request }) => {
    asked.push({ path: 'link', body: await request.json() });
    return new HttpResponse(null, { status: 204 });
  }),
  http.post('*/api/v1/auth/session', async ({ request }) => {
    asked.push({ path: 'session', body: await request.json() });
    signedIn = true;
    return new HttpResponse(null, { status: 204 });
  }),
);

beforeAll(() => {
  server.listen({ onUnhandledFrame: 'error' });
});
afterEach(() => {
  cleanup();
  server.resetHandlers();
  asked = [];
  signedIn = false;
});
afterAll(() => {
  server.close();
});

const token = 'a1'.repeat(32);

async function askFor(address: string) {
  fireEvent.change(await screen.findByLabelText('Email'), { target: { value: address } });
  fireEvent.click(screen.getByRole('button', { name: 'Send me a sign-in link' }));
}

test('R8-SignIn: asks for the address, and hides the passkey until there is one', async () => {
  renderAt('/sign-in');
  expect(await screen.findByRole('heading', { level: 1, name: 'Sign in' })).toBeTruthy();
  expect(screen.getByText('One owner, one city. No password: we send a link.')).toBeTruthy();
  expect(screen.getByPlaceholderText('you@example.com')).toBeTruthy();
  expect(screen.getByText('Only you can sign in. Other people can be invited later.')).toBeTruthy();
  expect(screen.queryByText('Use a passkey')).toBeNull();
  expect(screen.getAllByRole('button')).toHaveLength(1);
});

test('R8-SignIn-Sent: says the same whoever asked, and offers another address', async () => {
  renderAt('/sign-in');
  await askFor('stranger@example.com');
  expect(await screen.findByRole('heading', { level: 1, name: 'Check your email' })).toBeTruthy();
  expect(
    screen.getByText(
      'If this address can sign in, a link is on its way. It works for 15 minutes, once.',
    ),
  ).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Open the city' })).toBeNull();
  expect(asked).toEqual([{ path: 'link', body: { email: 'stranger@example.com' } }]);

  fireEvent.click(screen.getByText('Use another address'));
  expect(await screen.findByRole('heading', { level: 1, name: 'Sign in' })).toBeTruthy();
});

test('Enter in the field asks for the link too', async () => {
  renderAt('/sign-in');
  const field = await screen.findByLabelText('Email');
  fireEvent.change(field, { target: { value: 'owner@example.com' } });
  const form = field.closest('form');
  if (!form) throw new Error('the field is in no form, so Enter would do nothing');
  fireEvent.submit(form);
  expect(await screen.findByText('Check your email')).toBeTruthy();
});

test.each([
  [
    'R8-SignIn-Wrong',
    () => problem(422, 'not-an-email-address'),
    'This is not an email address. Check the spelling.',
  ],
  [
    'too many tries',
    () => problem(429, 'too-many-tries'),
    'Too many tries. Wait a few minutes, then try again.',
  ],
  [
    'a server that failed',
    () => problem(500, 'server-error'),
    'The link was not sent. Check your connection, then try again.',
  ],
  [
    'no answer',
    () => HttpResponse.error(),
    'The link was not sent. Check your connection, then try again.',
  ],
  [
    'an answer that is not ours',
    () => new HttpResponse('<h1>502</h1>', { status: 502 }),
    'The link was not sent. Check your connection, then try again.',
  ],
])('%s: the error stands at the field, and the address stays', async (_, answer, words) => {
  server.use(http.post('*/api/v1/auth/link', answer));
  renderAt('/sign-in');
  await askFor('owner@example');
  const message = await screen.findByText(words);
  const field = screen.getByLabelText<HTMLInputElement>('Email');
  expect(field.value).toBe('owner@example');
  expect(field.getAttribute('aria-invalid')).toBe('true');
  expect(field.getAttribute('aria-describedby')).toBe(message.closest('[id]')?.id);
  expect(document.activeElement).toBe(field);
});

test('F20: opening the link does not use it, pressing the button does', async () => {
  const { location } = renderAt(`/sign-in#${token}`);
  const open = await screen.findByRole('button', { name: 'Open the city' });
  expect(screen.getByRole('heading', { level: 1, name: 'Sign in' })).toBeTruthy();
  expect(screen.queryByLabelText('Email')).toBeNull();
  expect(asked).toEqual([]);

  fireEvent.click(open);
  await waitFor(() => {
    expect(location()).toBe('/');
  });
  expect(asked).toEqual([{ path: 'session', body: { token } }]);
});

test('F20: a link that no longer works offers a new one', async () => {
  server.use(http.post('*/api/v1/auth/session', () => problem(410, 'link-no-longer-works')));
  renderAt(`/sign-in#${token}`);
  fireEvent.click(await screen.findByRole('button', { name: 'Open the city' }));
  expect(
    await screen.findByRole('heading', { level: 1, name: 'This link no longer works' }),
  ).toBeTruthy();
  expect(screen.getByText('A link works for 15 minutes, once.')).toBeTruthy();
  await askFor('owner@example.com');
  expect(await screen.findByText('Check your email')).toBeTruthy();
});

test.each([
  ['no answer', () => HttpResponse.error(), 'Connection lost'],
  [
    'too many tries',
    () => problem(429, 'too-many-tries'),
    'Too many tries. Wait a few minutes, then try again.',
  ],
])('opening the city with %s says so and can be tried again', async (_, answer, words) => {
  server.use(http.post('*/api/v1/auth/session', answer, { once: true }));
  const { location } = renderAt(`/sign-in#${token}`);
  fireEvent.click(await screen.findByRole('button', { name: 'Open the city' }));
  expect((await screen.findByRole('alert')).textContent).toBe(words);
  fireEvent.click(screen.getByRole('button', { name: 'Open the city' }));
  await waitFor(() => {
    expect(location()).toBe('/');
  });
});

test('every other page sends someone who is not signed in to sign in', async () => {
  const { location } = renderAt('/');
  expect(await screen.findByRole('heading', { level: 1, name: 'Sign in' })).toBeTruthy();
  expect(location()).toBe('/sign-in');
});

test('someone who is signed in goes straight in', async () => {
  signedIn = true;
  const { location } = renderAt('/sign-in');
  await waitFor(() => {
    expect(location()).toBe('/');
  });
});

test('the page always has the look of day', async () => {
  renderAt('/sign-in');
  await screen.findByLabelText('Email');
  expect(document.querySelector('[data-theme]')).toBeNull();
  expect(document.querySelector('.go')).toBeTruthy();
});

test('a screen reader hears each new card, and the browser tab names it', async () => {
  renderAt('/sign-in');
  await screen.findByLabelText('Email');
  expect(document.title).toBe('Sign in | Growth OS');
  // Arriving takes the focus from nobody.
  expect(document.activeElement).toBe(document.body);

  await askFor('owner@example.com');
  const sent = await screen.findByRole('heading', { name: 'Check your email' });
  expect(document.activeElement).toBe(sent);
  expect(document.title).toBe('Check your email | Growth OS');

  fireEvent.click(screen.getByText('Use another address'));
  expect(document.activeElement).toBe(await screen.findByRole('heading', { name: 'Sign in' }));
});

test('a screen reader hears that the link no longer works', async () => {
  server.use(http.post('*/api/v1/auth/session', () => problem(410, 'link-no-longer-works')));
  renderAt(`/sign-in#${token}`);
  fireEvent.click(await screen.findByRole('button', { name: 'Open the city' }));
  const old = await screen.findByRole('heading', { name: 'This link no longer works' });
  expect(document.activeElement).toBe(old);
});

test('after "Open the city" fails, the button has the focus again', async () => {
  server.use(http.post('*/api/v1/auth/session', () => HttpResponse.error()));
  renderAt(`/sign-in#${token}`);
  const open = await screen.findByRole('button', { name: 'Open the city' });
  open.focus();
  fireEvent.click(open);
  await screen.findByRole('alert');
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Open the city' }));
  });
});

test.each(['/', '/sign-in'])(
  '%s says when the server is away, and tries again',
  async (address) => {
    server.use(http.get('*/api/v1/settings', () => HttpResponse.error(), { once: true }));
    renderAt(address);
    const heading = await screen.findByRole('heading', { level: 1, name: 'Connection lost' });
    expect(heading.closest('.go')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByLabelText('Email')).toBeTruthy();
  },
);

test('pressing twice asks once', async () => {
  renderAt('/sign-in');
  const field = await screen.findByLabelText('Email');
  fireEvent.change(field, { target: { value: 'owner@example.com' } });
  const form = field.closest('form');
  if (!form) throw new Error('no form');
  fireEvent.submit(form);
  fireEvent.submit(form);
  await screen.findByText('Check your email');
  expect(asked).toHaveLength(1);
});

test('the used link does not stay in the way back', async () => {
  const { steps } = renderAt(`/sign-in#${token}`);
  fireEvent.click(await screen.findByRole('button', { name: 'Open the city' }));
  await waitFor(() => {
    expect(asked).toHaveLength(1);
  });
  await waitFor(() => {
    expect(steps()).toEqual({ address: '/', behind: false });
  });
});

test('"Try again" keeps its place while the server stays away', async () => {
  let tries = 0;
  server.use(
    http.get('*/api/v1/settings', () => {
      tries += 1;
      return HttpResponse.error();
    }),
  );
  renderAt('/');
  const button = await screen.findByRole('button', { name: 'Try again' });
  button.focus();
  for (const count of [2, 3]) {
    fireEvent.click(button);
    await waitFor(() => {
      expect(tries).toBe(count);
      expect(button).toHaveProperty('disabled', false);
    });
    // The same button, still on the page and with the focus.
    expect(document.activeElement).toBe(button);
  }
});

test('the browser tab does not keep the name of the sign-in card', async () => {
  const { location } = renderAt(`/sign-in#${token}`);
  fireEvent.click(await screen.findByRole('button', { name: 'Open the city' }));
  await waitFor(() => {
    expect(location()).toBe('/');
  });
  await waitFor(() => {
    expect(document.title).toBe('Growth OS');
  });
});
