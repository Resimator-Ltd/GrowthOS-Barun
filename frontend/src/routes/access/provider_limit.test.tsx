import { act, fireEvent, screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Access, ModelProvider } from '../../api/access';
import { access, atItsLimit } from '../../testing/access';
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

const [deepSeek, mistral] = access.providers as [ModelProvider, ModelProvider, ModelProvider];
const put = '*/api/v1/access/providers/:id/limit';
const row = (name: string) =>
  within(screen.getByRole('region', { name: 'Model providers' })).getByText(name).nextElementSibling
    ?.textContent;
const banner = (title: string) => {
  const found = screen.getByText(title).closest<HTMLElement>('.go-banner');
  if (!found) throw new Error('no banner');
  return found;
};
const only = (one: ModelProvider): Access => ({ ...access, providers: [one] });

async function open(shown: Access = access) {
  state.access = shown;
  const page = renderAt('/access');
  await screen.findByRole('heading', { level: 1, name: 'Costs and access' });
  await act(() => vi.advanceTimersByTimeAsync(600));
  return page;
}
async function manage(name: string) {
  fireEvent.click(screen.getByRole('button', { name: `Manage ${name}` }));
  const dialog = within(await screen.findByRole('dialog', { name }));
  // A click right after it opened belongs to the one that opened it.
  await act(() => vi.advanceTimersByTimeAsync(600));
  return dialog;
}
const field = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Limit a month' });
function write(limit: string, button = 'Save the limit') {
  fireEvent.change(field(), { target: { value: limit } });
  fireEvent.click(screen.getByRole('button', { name: button }));
}
/** Takes the limit as the server does. */
function takes() {
  const asked: unknown[] = [];
  server.use(
    http.put<{ id: string }>(put, async ({ params: { id }, request }) => {
      const { limitCents } = (await request.json()) as { limitCents: number };
      asked.push([id, limitCents]);
      state.access = {
        ...state.access,
        providers: state.access.providers.map((one) =>
          one.id === id && mistral.limit
            ? { ...one, limit: { ...mistral.limit, cents: limitCents } }
            : one,
        ),
      };
      return HttpResponse.json(state.access);
    }),
  );
  return asked;
}

test('R7-Access-Provider-Limit: a provider at its limit says who goes on, and leads to the question', async () => {
  const { location } = await open(atItsLimit());
  const at = banner('DeepSeek is at its limit');
  expect(at.textContent).toContain(
    '€800 of €800 this month. 14 agents work with their backups. Raise the limit, or leave it until 1 January.',
  );
  expect(at.className).toContain('act');
  expect(row('DeepSeek')).toBe(
    '2 models in use. €800 of an €800 limit. 14 agents are on their backups.',
  );
  fireEvent.click(within(at).getByRole('button', { name: 'Raise the limit' }));
  expect(location()).toBe('/inbox/00000000-0000-4000-8000-0000000000a1');
});

test('work without another provider stops, and the page says so', async () => {
  await open(atItsLimit({ withBackup: 1, withoutBackup: 2 }));
  expect(banner('DeepSeek is at its limit').textContent).toContain(
    '1 agent works with its backup. 2 agents have work without a backup from another provider, and that work stops. Raise',
  );
});

test('when nobody can go on, the provider is described as always', async () => {
  await open(atItsLimit({ withBackup: 0, withoutBackup: 1 }));
  expect(banner('DeepSeek is at its limit').textContent).toContain(
    'this month. 1 agent has work without a backup from another provider, and that work stops. Raise',
  );
  expect(row('DeepSeek')).toBe(
    '2 models in use. Hosted outside the EU, so no personal data. €800 of an €800 limit. Last used 10:12.',
  );
});

test('R-35: without a question nothing waits for you, and the limit is raised here', async () => {
  await open(atItsLimit({ question: null }));
  const at = banner('DeepSeek is at its limit');
  expect(at.className).not.toContain('act');
  fireEvent.click(within(at).getByRole('button', { name: 'Raise the limit' }));
  await screen.findByRole('dialog', { name: 'DeepSeek' });
  expect(field().value).toBe('800');
});

test('R-26: near its limit a provider is named before it stops', async () => {
  const limit = mistral.limit && { ...mistral.limit, stands: 'near' as const, millionths: 2e11 };
  await open(only({ ...mistral, limit }));
  const near = banner('Mistral is near its limit');
  expect(near.textContent).toContain(
    '€2,000 of €2,200 this month. At the limit, agents move to their backups and you are asked.',
  );
  expect(near.className).not.toContain('act');
  fireEvent.click(within(near).getByRole('button', { name: 'Change the limit' }));
  await screen.findByRole('dialog', { name: 'Mistral' });
});

test('below the limit there is no banner', async () => {
  await open();
  expect(document.querySelector('.go-banner')).toBeNull();
});

test('R7-Access-Provider-Manage: where it runs, who uses it, what it cost, and its limit', async () => {
  await open();
  const dialog = await manage('Mistral');
  const facts = dialog
    .getAllByRole('term')
    .map((term) => [term.textContent, term.nextElementSibling?.textContent]);
  expect(facts).toEqual([
    ['Where it runs', 'In the EU'],
    ['Used by', '38 agents'],
    ['This month', '€1,740'],
  ]);
  expect(field().value).toBe('2200');
  dialog.getByText('At the limit, agents move to their backups and you are asked.');
  // Its key comes with the vault.
  expect(dialog.queryByText(/key|remove/i)).toBeNull();
  fireEvent.click(dialog.getByRole('button', { name: 'Keep the limit' }));
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('R7-Access-Provider-Manage-2: outside the EU its models never see personal data', async () => {
  await open(only({ ...deepSeek, agents: 0 }));
  const dialog = await manage('DeepSeek');
  dialog.getByText('Outside the EU. Its models never see personal data.');
  dialog.getByText('No agent yet');
});

test('a new limit is saved, and the page says so', async () => {
  const asked = takes();
  await open();
  await manage('Mistral');
  write('2,500');
  await screen.findByText('Mistral may now cost €2,500 a month.');
  expect(asked).toEqual([[mistral.id, 250_000]]);
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(row('Mistral')).toContain('€1,740 of a €2,500 limit.');
});

test('a provider without a limit gets its first one', async () => {
  const asked = takes();
  await open(only({ ...mistral, limit: null }));
  expect(row('Mistral')).toContain('€1,740 this month.');
  const dialog = await manage('Mistral');
  expect(field().value).toBe('');
  dialog.getByRole('button', { name: 'Not now' });
  write('11000');
  await screen.findByText('Mistral may now cost €11,000 a month.');
  expect(asked).toEqual([[mistral.id, 1_100_000]]);
  expect(row('Mistral')).toContain('€1,740 of an €11,000 limit.');
});

test('what is no limit is not sent', async () => {
  const asked = takes();
  await open();
  await manage('Mistral');
  for (const wrong of ['', '0', '12.50', '-5', 'a lot']) {
    write(wrong);
    screen.getByText('Write a whole amount above 0.');
  }
  write('10,000,001');
  screen.getByText('Use at most €10,000,000.');
  expect(asked).toEqual([]);
});

test('what was not saved stays written, and the page says why', async () => {
  server.use(http.put(put, () => problem(500, 'server-error')));
  await open();
  await manage('Mistral');
  write('2500');
  await screen.findByText(/^The limit was not saved\. /);
  expect(field().value).toBe('2500');
  expect(row('Mistral')).toContain('€2,200 limit.');
});

test('a limit that changed meanwhile is not replaced unseen', async () => {
  const asked = takes();
  await open();
  await manage('Mistral');
  const limit = mistral.limit && { ...mistral.limit, cents: 300_000 };
  state.access = only({ ...mistral, limit });
  await act(() => vi.advanceTimersByTimeAsync(60_000));
  write('2500');
  screen.getByText('Meanwhile the limit is €3,000. Save again to replace it.');
  expect(asked).toEqual([]);
  fireEvent.click(screen.getByRole('button', { name: 'Save the limit' }));
  await screen.findByText('Mistral may now cost €2,500 a month.');
});

test('dollars are written as dollars, and what another currency cost stands beside them', async () => {
  const limit = mistral.limit && { ...mistral.limit, cents: 1_850, millionths: 5e8 };
  const cost = [
    { currency: 'EUR', millionths: 7e8 },
    { currency: 'USD', millionths: 5e8 },
  ];
  await open(only({ ...mistral, currency: 'USD', cost, limit }));
  expect(row('Mistral')).toContain('US$5 of a US$18.50 limit, and €7.');
  await manage('Mistral');
  screen.getByText('US$');
  expect(field().value).toBe('18.5');
});
