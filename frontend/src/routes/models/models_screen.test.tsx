import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { AgentModels, AllModels } from '../../api/models';
import { agents, at1015, employing } from '../../testing/agents';
import { allModels, choosing, euros, modelsOfClara, noModels } from '../../testing/models';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: at1015, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const part = (name: string) => within(screen.getByRole('region', { name }));
const table = (name: string) =>
  within(screen.getByRole('table', { name }))
    .getAllByRole('row')
    .map((row) => [...row.querySelectorAll('th, td')].map((cell) => cell.textContent));
const dialog = (name: string) => within(screen.getByRole('dialog', { name }));

async function open(models: AllModels = allModels, more = '') {
  state.models = models;
  const page = renderAt(`/agents/models${more}`);
  await screen.findByRole('heading', { level: 1, name: 'Models' });
  await pass(600);
  return page;
}

test('R7-Models-NoSuggestions: every model with who runs it, what it does and what it costs', async () => {
  await open();
  screen.getByText(
    'Which model does which work, and what it costs. 4 language models and 1 decision model from 3 providers, €2,310 this month.',
  );
  expect(table('By model')).toEqual([
    ['Model', 'Provider and place', 'Used for', 'Agents', 'This month'],
    ['DeepSeek V4 Pro', 'DeepSeek, outside the EU', 'Code, research', '8', '€390'],
    ['Mistral Large 3', 'Mistral, in the EU', 'Writing, reports', '14', '€980'],
    ['Mistral Medium 3.5', 'Mistral, in the EU', 'Drafts, and as a backup', '9', '€520'],
    ['Mistral Small 4', 'Mistral, in the EU', 'Only as a backup', '0', '€0'],
    [
      'Jev 1.13',
      'TypeSafe, in the EU',
      'Nothing yet. A decision model, not a language model',
      '0',
      'Under €1',
    ],
  ]);
  const providers = part('Providers');
  providers.getByText('3 models in use. €1,500 this month.');
  providers.getByText('1 model in use. €390 this month.');
  part('Rules').getByText('Personal data stays in the EU');
  part('Rules').getByText('Always keep a backup');
});

test('R7-Models-Business: another business is chosen, stands in the address and leads to its agents', async () => {
  const { steps, location } = await open();
  expect(table('By agent')).toEqual([
    ['Agent', 'Work', 'Model', 'Backup', 'This month'],
    ['Clara (Ads manager)', 'Ad copy', 'Mistral Large 3', 'Mistral Medium 3.5', '€31'],
    ['Clara (Ads manager)', 'Ad reports', 'Mistral Small 4', 'Mistral Medium 3.5', '€7'],
    ['Erik (Developer)', 'Code', 'DeepSeek V4 Pro', 'Mistral Large 3', '€64'],
  ]);
  screen.getByText('Invoice check. 3 kinds of work. Open an agent to change a model.');
  fireEvent.click(screen.getByRole('button', { name: /^Business/ }));
  fireEvent.click(screen.getByRole('option', { name: 'Table notes' }));
  await screen.findByText('Table notes. 1 kind of work. Open an agent to change a model.');
  expect(steps().address).toBe('/agents/models?business=table-notes');
  fireEvent.click(screen.getByRole('link', { name: 'Paolo (Manager)' }));
  expect(location()).toBe('/agent/paolo');
});

test('a link opens the business that it names, and agents of no business stand together', async () => {
  await open(allModels, '?business=none');
  expect(table('By agent')[1]?.[0]).toBe('Victoria (Chief)');
  screen.getByText('No single business. 1 kind of work. Open an agent to change a model.');
});

test('a link to a business without models shows the first one', async () => {
  await open(allModels, '?business=gone');
  expect(table('By agent')[1]?.[0]).toBe('Clara (Ads manager)');
});

test('R7-Models-Backup: a provider that does not answer stands on top, and its models say so', async () => {
  const since = '2026-12-25T09:50:00+02:00';
  await open({
    ...allModels,
    models: allModels.models.map((one) =>
      one.provider === 'DeepSeek' ? { ...one, quietSince: since } : one,
    ),
    providers: allModels.providers.map((one) =>
      one.name === 'DeepSeek' ? { ...one, quietSince: since, onBackup: 14 } : one,
    ),
  });
  screen.getByText('DeepSeek has not answered since 09:50');
  screen.getByText('14 agents work with their backups.');
  expect(screen.queryByText(/Mistral has not answered/)).toBeNull();
  expect(table('By model')[1]?.[0]).toBe('DeepSeek V4 Pro Does not answer');
});

test('the list of providers says which models Anthropic has', async () => {
  const [first, ...others] = allModels.providers;
  if (!first) throw new Error('one provider');
  await open({ ...allModels, providers: [{ ...first, name: 'Anthropic' }, ...others] });
  const part = within(screen.getByRole('region', { name: 'Providers' }));
  part.getByText('Anthropic, Claude models');
});

test('R7-Models-Empty: without a provider it says what that means', async () => {
  const { location } = await open(noModels);
  screen.getByText('No model provider is connected');
  screen.getByText(
    'Agents need a model to do any work. Connect a provider, then choose which model does which work.',
  );
  expect(screen.queryByRole('table')).toBeNull();
  screen.getByText('Which model does which work, and what it costs.');
  fireEvent.click(screen.getByRole('button', { name: 'Add a provider' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/access');
  });
});

test('R7-Models-Loading: the parts are on their way', async () => {
  server.use(http.get('*/api/v1/models', () => delay('infinite')));
  renderAt('/agents/models');
  await screen.findByRole('heading', { level: 1, name: 'Models' });
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  for (const name of ['By model', 'By agent'])
    expect(screen.getByRole('region', { name }).querySelector('.go-skel')).not.toBeNull();
});

test('R7-Models-Error: only this page is missing, and it can be tried again', async () => {
  server.use(http.get('*/api/v1/models', () => HttpResponse.error()));
  renderAt('/agents/models');
  await screen.findByText('The models could not be loaded');
  screen.getByText('The agents keep working with the models they have. Only this page is missing.');
  server.resetHandlers();
  state.models = allModels;
  press('Try again');
  await screen.findByRole('table', { name: 'By model' });
});

test('amounts in two currencies are not added', async () => {
  await open({ ...allModels, cost: [...euros(3), { millionths: 400_000_000, currency: 'USD' }] });
  screen.getByText(/from 3 providers, €3 and US\$4 this month\./);
});

test('nobody has a model yet', async () => {
  await open({ ...allModels, work: [] });
  screen.getByText('No agent has a model yet.');
  expect(screen.queryByRole('table', { name: 'By agent' })).toBeNull();
});

// The models of one agent.

async function openClara(models: AgentModels = modelsOfClara) {
  employing(fake, agents.working);
  const has = choosing(fake, models);
  const page = renderAt('/agent/clara');
  await screen.findByRole('heading', { level: 1, name: 'Clara (Ads manager)' });
  await screen.findByRole('heading', { level: 2, name: 'Models' });
  await pass(600);
  return { ...page, has };
}
const row = (name: RegExp) => screen.getByRole('button', { name });
const askFor = async (name: RegExp) => {
  const button = row(name);
  button.focus();
  fireEvent.click(button);
  await pass(600);
};
const radio = (name: RegExp) =>
  within(screen.getByRole('dialog')).getByRole<HTMLInputElement>('radio', { name });
const backup = () => within(screen.getByRole('dialog')).getByRole('button', { name: /^Backup/ });

test('R2-Agent: the models of an agent stand on its page, with what they cost', async () => {
  const { location } = await openClara();
  row(/^Ad copy.*Mistral Large 3\. Backup: Mistral Medium 3\.5\.$/);
  screen.getByText('€38 this month.');
  fireEvent.click(screen.getByRole('link', { name: 'Models for every agent' }));
  expect(location()).toBe('/agents/models');
});

test('R2-Agent-Model: another model is chosen, the old one becomes the backup, and it can be undone', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  const asks = dialog('A model for ad copy');
  // One of them is paid in another currency, so it is not every one.
  asks.getByText('This work holds no personal data, so models outside the EU may do it too.');
  expect(radio(/^Mistral Large 3/).checked).toBe(true);
  asks.getByText('In use now. €31 this month.');
  asks.getByText('DeepSeek, outside the EU. About €7 for the work of this month.');
  asks.getByText('Takes over if the first model does not answer.');
  expect(backup().textContent).toBe('Mistral Medium 3.5');
  fireEvent.click(radio(/^DeepSeek/));
  expect(backup().textContent).toBe('Mistral Large 3');
  fireEvent.click(asks.getByRole('button', { name: 'Use this model' }));
  await screen.findByText('Clara uses DeepSeek V4.1 Flash for ad copy from the next task.');
  expect(state.asked).toEqual([
    {
      path: 'models',
      body: { choice: 'first', model: 'DeepSeek V4.1 Flash', backup: 'Mistral Large 3' },
    },
  ]);
  row(/^Ad copy.*DeepSeek V4\.1 Flash\. Backup: Mistral Large 3\.$/);
  expect(document.activeElement).toBe(row(/^Ad copy/));
  press('Undo');
  await vi.waitFor(() => {
    row(/^Ad copy.*Mistral Large 3\. Backup: Mistral Medium 3\.5\.$/);
  });
  expect(state.asked[1]).toEqual({ path: 'undo models', body: 'made 1' });
  expect(screen.queryByText(/from the next task/)).toBeNull();
});

test('R2-Agent-Model-2, R-20: what may not see personal data stands apart with the reason', async () => {
  await openClara();
  await askFor(/^Answers to customers/);
  const asks = dialog('A model for answers to customers');
  asks.getByText(
    'This work holds personal data, so only models in the EU that are allowed to see it may do it.',
  );
  expect(asks.queryByRole('radio', { name: /^DeepSeek/ })).toBeNull();
  asks.getByText('May not do this work');
  asks.getByText('DeepSeek V4.1 Flash');
  asks.getByText('It runs outside the EU.');
  asks.getByText('Mistral Open 1');
  asks.getByText('It is not allowed to see personal data.');
  fireEvent.click(backup());
  expect(asks.getAllByRole('option').map((one) => one.textContent)).toEqual(['Mistral Medium 3.5']);
});

test('a model that is paid in another currency says so', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  dialog('A model for ad copy').getByText(
    'It is paid in another currency than the limit of Clara.',
  );
});

test('the owner takes another backup, and it stays when another model is chosen', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  fireEvent.click(backup());
  fireEvent.click(screen.getByRole('option', { name: 'Mistral Medium 3.5' }));
  fireEvent.click(radio(/^Mistral Medium/));
  // It cannot be its own backup.
  expect(backup().textContent).toBe('Mistral Large 3');
  fireEvent.click(radio(/^DeepSeek/));
  expect(backup().textContent).toBe('Mistral Medium 3.5');
});

test('nothing is asked of the server when nothing changes', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  press('Use this model');
  expect(screen.queryByRole('dialog')).toBeNull();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  press('Keep it as it is');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(state.asked).toEqual([]);
  expect(document.activeElement).toBe(row(/^Ad copy/));
});

test('a choice that changed meanwhile is not replaced, and nobody says that it was', async () => {
  const { has } = await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  has.models = {
    ...has.models,
    work: has.models.work.map((one) => ({ ...one, choice: `${one.choice} newer` })),
  };
  press('Use this model');
  await screen.findByText(
    'Nothing was changed. This has changed meanwhile. Look at it again, then decide.',
  );
  expect(screen.queryByText(/from the next task/)).toBeNull();
});

test('when nobody knows whether it was changed, the page does not say that it was', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  server.use(http.put('*/api/v1/agents/:id/models', () => HttpResponse.error()));
  server.use(http.get('*/api/v1/agents/:id/models', () => HttpResponse.error()));
  press('Use this model');
  await screen.findByText(/^It may not be changed\./);
  expect(radio(/^DeepSeek/).checked).toBe(true);
});

test('when the answer is lost and the model is there, it is changed and can be undone', async () => {
  const { has } = await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  server.use(
    http.put('*/api/v1/agents/:id/models', () => {
      const [ads, ...others] = has.models.work;
      if (!ads) throw new Error('no work');
      const made = { ...ads, choice: 'made', model: 'DeepSeek V4.1 Flash', backup: ads.model };
      has.models = { ...has.models, work: [made, ...others] };
      return HttpResponse.error();
    }),
  );
  press('Use this model');
  await screen.findByText('Clara uses DeepSeek V4.1 Flash for ad copy from the next task.');
  press('Undo');
  await vi.waitFor(() => {
    expect(state.asked).toEqual([{ path: 'undo models', body: 'made' }]);
  });
});

test('the models open from the company chart, and lead back to it', async () => {
  state.models = allModels;
  const { location } = renderAt('/agents');
  await screen.findByRole('button', { name: 'Models' });
  press('Models');
  await screen.findByRole('table', { name: 'By model' });
  expect(location()).toBe('/agents/models');
  press('Company chart');
  await vi.waitFor(() => {
    expect(location()).toBe('/agents');
  });
});

test('what the old model cost is not said of the new one', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  press('Use this model');
  await screen.findByText(/from the next task/);
  await askFor(/^Ad copy/);
  expect(radio(/^DeepSeek/).checked).toBe(true);
  screen.getByText('In use now. €0 this month.');
});

test('saved, but the answer and the next one were lost: pressing again finds it done', async () => {
  const { has } = await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  let away = true;
  server.use(
    http.put('*/api/v1/agents/:id/models', () => {
      if (!away) return problem(409, 'models-changed', ['This has changed meanwhile', 'Look.']);
      const [ads, ...others] = has.models.work;
      if (!ads) throw new Error('no work');
      const made = { ...ads, choice: 'made', model: 'DeepSeek V4.1 Flash', backup: ads.model };
      has.models = { ...has.models, work: [made, ...others] };
      return HttpResponse.error();
    }),
    http.get('*/api/v1/agents/:id/models', () =>
      away ? HttpResponse.error() : HttpResponse.json(has.models),
    ),
  );
  press('Use this model');
  await screen.findByText(/^It may not be changed\./);
  away = false;
  press('Use this model');
  await screen.findByText('Clara uses DeepSeek V4.1 Flash for ad copy from the next task.');
  press('Undo');
  await vi.waitFor(() => {
    expect(state.asked).toEqual([{ path: 'undo models', body: 'made' }]);
  });
});

test('Undo takes back only what was chosen here, and nothing is said that another window changed', async () => {
  const { has } = await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  server.use(
    http.get('*/api/v1/agents/:id/models', () => {
      // Between the answer and the next question another window takes a third model.
      const work = has.models.work.map((one) =>
        one.choice === 'made 1' ? { ...one, choice: 'theirs', model: 'Mistral Medium 3.5' } : one,
      );
      return HttpResponse.json({ ...has.models, work });
    }),
  );
  press('Use this model');
  await vi.waitFor(() => {
    row(/^Ad copy.*Mistral Medium 3\.5\. Backup/);
  });
  expect(screen.queryByText(/Clara uses/)).toBeNull();
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  screen.getByText('Another model was chosen meanwhile');
});

test('another backup alone is called that', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(backup());
  fireEvent.click(screen.getByRole('option', { name: 'DeepSeek V4.1 Flash' }));
  press('Use this model');
  await screen.findByText(
    'Clara has DeepSeek V4.1 Flash as the backup for ad copy from the next task.',
  );
});

test('Escape closes the open list and not the dialog', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(backup());
  screen.getByRole('listbox');
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(screen.queryByRole('listbox')).toBeNull();
  screen.getByRole('dialog');
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('R-17: old models of an agent say how old they are', async () => {
  await openClara();
  server.use(http.get('*/api/v1/agents/:id/models', () => HttpResponse.error()));
  await pass(31_000);
  await screen.findByText('Connection lost');
  screen.getByText(/^Showing what we knew at 10:15\.$/);
  row(/^Ad copy/);
});

test('what agents do for you and for each other says so', async () => {
  const [ads] = modelsOfClara.work;
  if (!ads) throw new Error('no work');
  const named = (kind: string) => ({ ...ads, choice: kind, kind });
  await openClara({ ...modelsOfClara, work: [named('answers'), named('checking')] });
  row(/^Checking the work of others/);
  await askFor(/^Answers to your questions/);
  dialog('A model for answers to your questions');
});

test('after a change the message names the work in the same words', async () => {
  const [ads] = modelsOfClara.work;
  if (!ads) throw new Error('no work');
  await openClara({ ...modelsOfClara, work: [{ ...ads, kind: 'answers' }] });
  await askFor(/^Answers to your questions/);
  fireEvent.click(radio(/^DeepSeek/));
  press('Use this model');
  await screen.findByText(
    'Clara uses DeepSeek V4.1 Flash for answers to your questions from the next task.',
  );
});

test('the page of all models names that work in the same words', async () => {
  const [first, ...others] = allModels.models;
  if (!first) throw new Error('no model');
  const models = [{ ...first, usedFor: ['answers', 'checking'] }, ...others];
  await open({ ...allModels, models }, '?business=none');
  expect(table('By agent')[1]?.[1]).toBe('Checking the work of others');
  expect(table('By model')[1]).toContain('Answers to your questions, checking the work of others');
});

test('models outside the EU are offered only when one of them may do it', async () => {
  const [ads, ...others] = modelsOfClara.work;
  if (!ads) throw new Error('no work');
  const options = ads.options.map((one) =>
    one.hostedInEu ? one : { ...one, refused: 'currency' as const },
  );
  await openClara({ ...modelsOfClara, work: [{ ...ads, options }, ...others] });
  await askFor(/^Ad copy/);
  screen.getByText('This work holds no personal data.');
});

test('an undo that came too late says so', async () => {
  await openClara();
  await askFor(/^Ad copy/);
  fireEvent.click(radio(/^DeepSeek/));
  press('Use this model');
  await screen.findByText(/from the next task/);
  server.use(
    http.post('*/api/v1/agents/:id/models/undo', () =>
      problem(409, 'undo-over', ['This can no longer be undone', 'Choose the model again.']),
    ),
  );
  press('Undo');
  await screen.findByText('The model was not changed back');
  screen.getByText('This can no longer be undone. Choose the model again.');
});

test('an agent without a model says that it cannot work', async () => {
  await openClara({ cost: [], work: [] });
  screen.getByText('No AI model is set for Clara yet, so no work can start.');
  screen.getByRole('link', { name: 'Models for every agent' });
});

test('the models of an agent that did not load are not said to be none', async () => {
  employing(fake, agents.working);
  server.use(http.get('*/api/v1/agents/:id/models', () => HttpResponse.error()));
  renderAt('/agent/clara');
  await screen.findByRole('heading', { level: 2, name: 'Models' });
  await screen.findByText('The models could not be loaded');
  expect(screen.queryByText(/No AI model is set/)).toBeNull();
});
