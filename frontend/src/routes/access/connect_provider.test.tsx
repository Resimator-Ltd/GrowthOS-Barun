import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Access } from '../../api/access';
import { access, nothingYet } from '../../testing/access';
import { at1015 } from '../../testing/agents';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const { server, state } = fakeServer();
beforeEach(() => {
  vi.useFakeTimers({ now: at1015, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

/** Invented. */
const KEY = 'an invented key';
const post = '*/api/v1/access/providers';
const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const keyField = () => screen.getByLabelText<HTMLInputElement>('Key');
const limitField = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Limit a month' });

async function open(shown: Access = nothingYet) {
  state.access = shown;
  const page = renderAt('/access');
  await screen.findByRole('heading', { level: 1, name: 'Costs and access' });
  await pass(600);
  return page;
}
async function openDialog(shown?: Access, name = 'Mistral') {
  const page = await open(shown);
  press(`Connect ${name}`);
  const dialog = within(await screen.findByRole('dialog', { name: 'Add a model provider' }));
  await pass(600);
  return { ...page, dialog };
}
function fill(key = KEY, limit = '300') {
  fireEvent.change(keyField(), { target: { value: key } });
  fireEvent.change(limitField(), { target: { value: limit } });
  press('Connect and test');
}
const connected = (): Access => {
  const [, mistral] = access.providers;
  if (!mistral) throw new Error('no provider');
  const { limit } = mistral;
  const one = {
    ...mistral,
    hosted: 'eu-and-efta' as const,
    inUse: 0,
    agents: 0,
    cost: [],
    lastUsedAt: null,
    limit: limit && { ...limit, cents: 30_000, millionths: 0 },
  };
  return { ...nothingYet, providers: [one], canConnect: [] };
};
/** Takes the key as the server does. */
function takes() {
  const asked: unknown[] = [];
  server.use(
    http.post(post, async ({ request }) => {
      asked.push(await request.json());
      state.access = connected();
      return HttpResponse.json(state.access);
    }),
  );
  return asked;
}

test('a provider that is not connected says so and leads to the dialog', async () => {
  await open();
  const region = within(screen.getByRole('region', { name: 'Model providers' }));
  region.getByText('Mistral');
  region.getByText('Not connected. By key.');
  region.getByText('Not connected');
  press('Connect Mistral');
  const dialog = within(await screen.findByRole('dialog', { name: 'Add a model provider' }));
  expect(dialog.getByLabelText<HTMLInputElement>('Key').type).toBe('password');
  // Where it runs is told and cannot be chosen (F72).
  dialog.getByText(/^In the EU, Norway, Iceland, Liechtenstein and Switzerland\./);
  expect(dialog.queryByLabelText('Where it runs')).toBeNull();
  dialog.getByText(/^First turn off training with your API data in the admin panel of Mistral\./);
});

test('a right key connects the provider, and is nowhere afterwards', async () => {
  const { location } = await openDialog();
  const asked = takes();
  fill();
  await screen.findByText('Mistral is connected');
  expect(asked).toEqual([{ name: 'Mistral', key: KEY, limitCents: 30_000 }]);
  expect(screen.queryByRole('dialog')).toBeNull();
  await waitFor(() => {
    expect(document.activeElement?.closest('section')?.getAttribute('aria-label')).toBe(
      'Model providers',
    );
  });
  screen.getByText('Connected');
  screen.getByRole('button', { name: 'Manage Mistral' });
  screen.getByText(/^0 models in use\. Hosted in the EU and EFTA\. €0 of a €300 limit/);
  const everywhere = [
    document.documentElement.outerHTML,
    JSON.stringify(Object.entries(localStorage)),
    JSON.stringify(Object.entries(sessionStorage)),
    location(),
  ];
  expect(everywhere.join()).not.toContain(KEY);
  const [inBanner] = screen.getAllByRole('button', { name: 'Open Models' });
  if (!inBanner) throw new Error('no button');
  fireEvent.click(inBanner);
  await waitFor(() => {
    expect(location()).toBe('/agents/models');
  });
});

test('a refused key says so at the field, which keeps the focus', async () => {
  const { dialog } = await openDialog();
  server.use(http.post(post, () => problem(422, 'key-refused')));
  fill();
  await dialog.findByText(
    'Mistral refused this key. Check that it was copied whole, then paste it again.',
  );
  expect(document.activeElement).toBe(keyField());
  expect(keyField().value).toBe(KEY);
  fireEvent.change(keyField(), { target: { value: 'another one' } });
  expect(dialog.queryByText(/refused this key/)).toBeNull();
});

test('a provider that did not answer is not told as a refused key', async () => {
  const { dialog } = await openDialog();
  const silent = {
    type: 'provider-silent',
    title: 'The provider did not answer, so the key was not tried',
    action: 'Try again in a few minutes.',
  };
  server.use(http.post(post, () => HttpResponse.json(silent, { status: 422 })));
  fill();
  await dialog.findByText(
    'Mistral was not connected. The provider did not answer, so the key was not tried. Try again in a few minutes.',
  );
  expect(dialog.queryByText(/refused/)).toBeNull();
});

test('without an answer the page looks whether it is connected', async () => {
  const { dialog } = await openDialog();
  server.use(
    http.post(post, () => HttpResponse.error()),
    http.get('*/api/v1/access', () => HttpResponse.error()),
  );
  fill();
  await dialog.findByText(/^Mistral may not be connected\./);
  server.resetHandlers();
  server.use(
    http.post(post, () => {
      state.access = connected();
      return HttpResponse.error();
    }),
  );
  press('Connect and test');
  await screen.findByText('Mistral is connected');
});

test('one that another window connected first says so, and keeps nothing of this key', async () => {
  const { dialog } = await openDialog();
  fireEvent.change(keyField(), { target: { value: KEY } });
  state.access = connected();
  act(() => {
    window.dispatchEvent(new Event('focus'));
  });
  await pass(60_000);
  // It has not gone without a word.
  dialog.getByText('Add a model provider');
  server.use(http.post(post, () => problem(409, 'provider-connected')));
  fill();
  await dialog.findByText(
    'Mistral was connected in another window meanwhile. This key and this limit were not kept.',
  );
  expect(screen.queryByText('Mistral is connected')).toBeNull();
});

test('one that was known and is still without a key is not told as connected', async () => {
  const providers = access.providers.map((one) =>
    one.name === 'Mistral' ? { ...one, connected: false } : one,
  );
  const { dialog } = await openDialog({ ...access, providers, canConnect: nothingYet.canConnect });
  server.use(http.post(post, () => HttpResponse.error()));
  fill();
  await dialog.findByText(/^Mistral was not connected\./);
});

test('one whose models are in use does not say that nobody uses them', async () => {
  const providers = access.providers.map((one) =>
    one.name === 'Mistral' ? { ...one, connected: false } : one,
  );
  await openDialog({ ...access, providers, canConnect: nothingYet.canConnect });
  server.use(
    http.post(post, () => {
      state.access = access;
      return HttpResponse.json(access);
    }),
  );
  fill();
  await screen.findByText('Mistral is connected');
  screen.getByText('Its models that agents use are asked from now on.');
  expect(screen.queryByText(/No agent uses its models yet/)).toBeNull();
});

test('what is missing is said before anybody is asked', async () => {
  const { dialog } = await openDialog();
  const asked = takes();
  press('Connect and test');
  dialog.getByText('Paste the key first.');
  expect(document.activeElement).toBe(keyField());
  fill(KEY, '');
  dialog.getByText('Write a whole amount above 0.');
  expect(document.activeElement).toBe(limitField());
  fill(KEY, '20000000');
  dialog.getByText(/^Use at most €10,000,000/);
  await pass(600);
  expect(asked).toEqual([]);
});

test('a key never goes to another provider than the one it was pasted for', async () => {
  const two = [
    ...nothingYet.canConnect,
    { name: 'OpenAI', hosted: 'outside-eu' as const, currency: 'EUR' },
  ];
  const { dialog } = await openDialog({ ...nothingYet, canConnect: two });
  fireEvent.change(keyField(), { target: { value: KEY } });
  fireEvent.click(dialog.getByRole('button', { name: 'Provider' }));
  fireEvent.click(await screen.findByRole('option', { name: 'OpenAI' }));
  expect(keyField().value).toBe('');
  dialog.getByText('Outside the EU. Its models never see personal data.');
  // What the owner should know before the key goes in, and what is only true of Mistral is gone.
  dialog.getByText(/^OpenAI bills in dollars\. Growth OS counts a dollar as €0\.95/);
  expect(dialog.queryByText(/^First turn off training/)).toBeNull();
});

test('before a key goes to DeepSeek the owner reads what happens with the data', async () => {
  const known = { name: 'DeepSeek', hosted: 'outside-eu' as const, currency: 'EUR' };
  const { dialog } = await openDialog({ ...nothingYet, canConnect: [known] }, 'DeepSeek');
  dialog.getByText('Outside the EU. Its models never see personal data.');
  dialog.getByText(
    /^DeepSeek stores data in China and may train its models with it, so first turn off "Improve the model for everyone"/,
  );
});

test('Google is named by its models in the list, and the owner reads where data goes', async () => {
  const known = { name: 'Google', hosted: 'outside-eu' as const, currency: 'EUR' };
  const { dialog } = await openDialog({ ...nothingYet, canConnect: [known] }, 'Google');
  dialog.getByRole('button', { name: 'Provider' });
  dialog.getByText('Google, Gemini models');
  dialog.getByText(
    /^Google may store what agents send in any country where it has facilities, keeps it for 55 days/,
  );
});

test('lists say which models Anthropic has, and sentences only name it', async () => {
  const known = { name: 'Anthropic', hosted: 'outside-eu' as const, currency: 'EUR' };
  const both = { ...nothingYet, canConnect: [...nothingYet.canConnect, known] };
  const { dialog } = await openDialog(both);
  fireEvent.click(dialog.getByRole('button', { name: 'Provider' }));
  fireEvent.click(await screen.findByRole('option', { name: 'Anthropic, Claude models' }));
  dialog.getByText(/^The key is from the Claude Console\./);
  dialog.getByText('Outside the EU. Its models never see personal data.');
  press('Not now');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  screen.getByText('Anthropic, Claude models');
  screen.getByRole('button', { name: 'Connect Anthropic' });
});

test('closed and opened again, the dialog has forgotten the key', async () => {
  await openDialog();
  fireEvent.change(keyField(), { target: { value: KEY } });
  press('Not now');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  press('Connect Mistral');
  await screen.findByRole('dialog', { name: 'Add a model provider' });
  expect(keyField().value).toBe('');
});

test('one that is known without a key can be connected in its own row', async () => {
  const providers = access.providers.map((one) =>
    one.name === 'Mistral' ? { ...one, connected: false } : one,
  );
  await open({ ...access, providers, canConnect: nothingYet.canConnect });
  screen.getByText(/Not connected, so none of its models is asked\.$/);
  screen.getByRole('button', { name: 'Connect Mistral' });
  expect(screen.queryByRole('button', { name: 'Manage Mistral' })).toBeNull();
  expect(screen.getAllByText('Connected')).toHaveLength(2);
});

const put = '*/api/v1/access/providers/:id/key';
const [, mistral] = access.providers;
if (!mistral) throw new Error('no provider');
const later = (): Access => ({
  ...access,
  providers: access.providers.map((one) =>
    one.id === mistral.id ? { ...one, keySavedAt: '2026-12-25T08:15:00Z' } : one,
  ),
});
async function openReplacing() {
  const page = await open(access);
  press('Manage Mistral');
  const manage = within(await screen.findByRole('dialog', { name: 'Mistral' }));
  manage.getByText('Saved on 2 October. It is never shown.');
  await pass(600);
  press('Replace the key');
  const dialog = within(await screen.findByRole('dialog', { name: 'Replace the key of Mistral' }));
  expect(screen.getAllByRole('dialog')).toHaveLength(1);
  await pass(600);
  return { ...page, dialog };
}
function paste(key = KEY) {
  fireEvent.change(keyField(), { target: { value: key } });
  press('Test and replace');
}

test('another key takes the place of the old one', async () => {
  await openReplacing();
  const asked: unknown[] = [];
  server.use(
    http.put(put, async ({ params, request }) => {
      asked.push([params.id, await request.json()]);
      state.access = later();
      return HttpResponse.json(state.access);
    }),
  );
  paste();
  await screen.findByText('Mistral works with the new key.');
  expect(asked).toEqual([[mistral.id, { key: KEY }]]);
  expect(screen.queryByRole('dialog')).toBeNull();
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('aria-label')).toBe('Model providers');
  });
  expect(document.documentElement.outerHTML).not.toContain(KEY);
});

test('a key that was not taken leaves the old one, and says so', async () => {
  const { dialog } = await openReplacing();
  // A new key can be the moment from which its models see personal data.
  dialog.getByText(/^First turn off training with your API data in the admin panel of Mistral\./);
  press('Test and replace');
  dialog.getByText('Paste the key first.');
  server.use(http.put(put, () => problem(422, 'key-refused')));
  paste();
  await dialog.findByText(/^Mistral refused this key\./);
  expect(document.activeElement).toBe(keyField());
  server.use(http.put(put, () => problem(500, 'server-error')));
  await pass(600);
  paste('another');
  await dialog.findByText(/^The key may not be replaced\./);
});

test('only the server says that this key counts, not a new day beside it', async () => {
  const { dialog } = await openReplacing();
  // Another window replaces it, and ours gets no answer.
  server.use(
    http.put(put, () => {
      state.access = later();
      return HttpResponse.error();
    }),
  );
  paste();
  await dialog.findByText(/^The key may not be replaced\./);
  // The page knows that day now, and the server fails.
  server.use(http.put(put, () => problem(500, 'server-error')));
  await pass(600);
  press('Test and replace');
  await waitFor(() => {
    expect(screen.getByRole('button', { name: 'Test and replace' }).getAttribute('aria-busy')).toBe(
      null,
    );
  });
  dialog.getByText(/^The key may not be replaced\./);
  expect(screen.queryByText('Mistral works with the new key.')).toBeNull();
  // It is no longer connected.
  server.use(http.put(put, () => problem(404, 'not-found')));
  await pass(600);
  press('Test and replace');
  await dialog.findByText(/^The key was not replaced\./);
});

test('while a key is tried the dialog stays, and no browser keeps the key', async () => {
  const { dialog } = await openReplacing();
  const gate = new EventTarget();
  const slow = new Promise((done) => {
    gate.addEventListener('open', done);
  });
  server.use(
    http.put(put, async () => {
      await slow;
      state.access = later();
      return HttpResponse.json(state.access);
    }),
  );
  paste();
  await pass(600);
  press('Keep the old key');
  dialog.getByLabelText('Key');
  const kept = [...Object.entries(localStorage), ...Object.entries(sessionStorage)];
  expect(JSON.stringify(kept)).not.toContain(KEY);
  gate.dispatchEvent(new Event('open'));
  await screen.findByText('Mistral works with the new key.');
});

test('the newest word stands, also right after a limit was saved', async () => {
  await openReplacing();
  press('Keep the old key');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  server.use(
    http.put('*/api/v1/access/providers/:id/limit', () => HttpResponse.json(state.access)),
    http.put(put, () => HttpResponse.json(state.access)),
  );
  press('Manage Mistral');
  await pass(600);
  press('Save the limit');
  await screen.findByText(/^Mistral may now cost/);
  await pass(600);
  press('Manage Mistral');
  await pass(600);
  press('Replace the key');
  await pass(600);
  paste();
  await screen.findByText('Mistral works with the new key.');
  expect(screen.queryByText(/^Mistral may now cost/)).toBeNull();
});

test('one without a key has none to replace', async () => {
  const providers = access.providers.map((one) => ({ ...one, connected: false, keySavedAt: null }));
  await open({ ...access, providers });
  press('Manage Mistral');
  const manage = within(await screen.findByRole('dialog', { name: 'Mistral' }));
  expect(manage.queryByText(/Saved on/)).toBeNull();
  expect(manage.queryByRole('button', { name: 'Replace the key' })).toBeNull();
});
