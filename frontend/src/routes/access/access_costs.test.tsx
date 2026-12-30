import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Access, AiSpent } from '../../api/access';
import { access, nothingYet } from '../../testing/access';
import { at1015 } from '../../testing/agents';
import { euros } from '../../testing/models';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const { server, state } = fakeServer();
beforeEach(() => {
  vi.useFakeTimers({ now: at1015, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const part = (name: string) => within(screen.getByRole('region', { name }));
/** The name of a group, what it cost, and how the bar is read out. */
const groups = () =>
  part('AI spend this month')
    .getAllByRole('listitem')
    .map((row) => [
      row.querySelector('.go-rname')?.textContent,
      row.querySelector('b')?.textContent,
      within(row).getByRole('img').getAttribute('aria-label'),
    ]);

async function open(shown: Access = access) {
  state.access = shown;
  const page = renderAt('/access');
  await screen.findByRole('heading', { level: 1, name: 'Costs and access' });
  await pass(600);
  return page;
}
const only = (more: Partial<AiSpent>): Access => ({
  ...access,
  spent: access.spent.map((one) => ({ ...one, ...more })),
});

test('R7-Access: who provides the models, where they run, what they cost and when they were used', async () => {
  await open();
  const providers = part('Model providers');
  providers.getByText(
    "Where the agents' models come from. Each agent's model is chosen in Models.",
  );
  for (const [name, text] of [
    [
      'DeepSeek',
      '2 models in use. Hosted outside the EU, so no personal data. €570 of an €800 limit. Last used 10:12.',
    ],
    ['Mistral', '3 models in use. Hosted in the EU. €1,740 of a €2,200 limit. Last used 10:14.'],
    [
      'TypeSafe',
      '1 model in use. Hosted in the EU and outside it. What runs outside never sees personal data. Under €1 of a €20 limit. Last used yesterday 14:10.',
    ],
  ] as const) {
    expect(providers.getByText(name).nextElementSibling?.textContent).toBe(text);
  }
  part('Who may use what').getByText('Each agent only reaches the tools named for it.');
});

test('R7-Access: what the AI cost, by whom, and for one finished task', async () => {
  await open();
  const spend = part('AI spend this month');
  spend.getByText('€2,310 of €3,000');
  spend.getByText('€690 left this month');
  spend.getByText('The limit is that of all agents together. Each one has its own.');
  spend.getByRole('img', { name: 'All agents spent €2,310 of €3,000' });
  expect(groups()).toEqual([
    ['Businesses, 30 agents', '−€1,510', 'Businesses, 30 agents −€1,510'],
    ['Shared teams, 11 agents', '−€620', 'Shared teams, 11 agents −€620'],
    ['Headquarters and auditors, 5 agents', '−€180', 'Headquarters and auditors, 5 agents −€180'],
  ]);
  // Hatched is burned, and solid is earned.
  expect(document.querySelectorAll('.go-burn')).toHaveLength(3);
  const task = part('Cost per finished task');
  expect(task.getByText('This month').parentElement?.textContent).toContain('€0.84');
  expect(task.getByText('Last month').parentElement?.textContent).toContain('€0.91');
});

test('a little is not called nothing, and never more is left than there is', async () => {
  const little = 40_000_000;
  await open({
    ...only({
      millionths: little,
      limitCents: 1299,
      groups: [{ group: 'headquarters', agents: 1, millionths: little }],
    }),
    perTask: euros(0.0004),
    perTaskBefore: [],
  });
  const spend = part('AI spend this month');
  spend.getByText('Under €1 of €12.99');
  spend.getByText('€12 left this month');
  expect(groups()).toEqual([
    [
      'Headquarters and auditors, 1 agent',
      'Under €1',
      'Headquarters and auditors, 1 agent Under €1',
    ],
  ]);
  const task = part('Cost per finished task');
  task.getByText('Under €0.01');
  task.getByText('€0');
});

test('nothing is left at the limit, and the bar shows more than that', async () => {
  await open(only({ millionths: 300_000_000_000 }));
  part('AI spend this month').getByText('Nothing left this month');
  expect(document.querySelector('.go-over')).toBeNull();
});

test('past the limit the bar says so', async () => {
  await open(only({ millionths: 310_000_000_000 }));
  part('AI spend this month').getByText('€3,100 of €3,000');
  part('AI spend this month').getByText('Nothing left this month');
  expect(document.querySelector('.go-over')).not.toBeNull();
});

test('two currencies stand by themselves', async () => {
  const dollars: AiSpent = {
    currency: 'USD',
    millionths: 500_000_000,
    limitCents: null,
    groups: [{ group: 'businesses', agents: 0, millionths: 500_000_000 }],
  };
  await open({
    ...access,
    spent: [...access.spent, dollars],
    perTask: [...euros(0.84), { millionths: 2_000_000, currency: 'USD' }],
  });
  const spend = part('AI spend this month');
  spend.getByText('€2,310 of €3,000');
  spend.getByText('US$5');
  spend.getByText('−US$5');
  // Nobody is left there, so nobody is counted.
  spend.getByText('Businesses');
  part('Cost per finished task').getByText('€0.84 and US$0.02');
});

test('without a provider, a task or a limit it says so', async () => {
  await open(nothingYet);
  part('Model providers').getByText('No model provider is connected');
  part('Model providers').getByText(
    'Agents need a model to do any work. Connecting one here comes later.',
  );
  const spend = part('AI spend this month');
  spend.getByText('All agents');
  expect(spend.queryByText(/The limit is/)).toBeNull();
  spend.getByText('€0');
  expect(spend.queryByText(/Headquarters/)).toBeNull();
  part('Cost per finished task').getByText('No task yet');
  part('Cost per finished task').getByText('No task');
});

test('without any agent there is still a sum', async () => {
  await open({ ...nothingYet, spent: [] });
  part('AI spend this month').getByText('€0');
});

test('a provider that never answered is not used yet', async () => {
  const [first] = access.providers;
  if (!first) throw new Error('no provider');
  await open({
    ...access,
    providers: [{ ...first, inUse: 0, cost: [], lastUsedAt: null, limit: null }],
  });
  part('Model providers').getByText(/^0 models in use\. .* €0 this month\. Not used yet\.$/);
});

test('it hangs under Settings and leads to Models', async () => {
  const { location } = await open();
  const menu = within(screen.getByRole('navigation', { name: 'Main' }));
  expect(menu.getByRole('button', { name: 'Settings' }).getAttribute('aria-current')).toBe('page');
  fireEvent.click(screen.getByRole('button', { name: 'Open Models' }));
  await screen.findByRole('heading', { level: 1, name: 'Models' });
  expect(location()).toBe('/agents/models');
});

test('the way back leads to Settings', async () => {
  const { location } = await open();
  fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Settings' }));
  await screen.findByRole('heading', { level: 1, name: 'Settings' });
  expect(location()).toBe('/settings');
});

test('while it loads, the parts stand where they will be', async () => {
  server.use(http.get('*/api/v1/access', () => delay('infinite')));
  renderAt('/access');
  await screen.findByRole('heading', { level: 1, name: 'Costs and access' });
  await pass(600);
  for (const name of ['Model providers', 'AI spend this month', 'Cost per finished task'])
    part(name);
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
});

test('what could not be loaded is asked for again', async () => {
  server.use(http.get('*/api/v1/access', () => problem(500, 'server-error'), { once: true }));
  renderAt('/access');
  await screen.findByText('Costs and access could not be loaded');
  screen.getByText('The agents keep working inside their limits. Only this page is missing.');
  server.use(http.get('*/api/v1/access', () => HttpResponse.json(access)));
  fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
  await screen.findByText('€2,310 of €3,000');
});
