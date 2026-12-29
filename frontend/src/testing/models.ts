import { http, HttpResponse } from 'msw';

import type {
  AgentModels,
  AgentWork,
  AllModels,
  KindOfWork,
  ModelOption,
  OneModel,
  Spent,
} from '../api/models';
import type { fakeServer } from './server';
import { problem } from './server';

/** So many euros, as the server counts them. */
export const euros = (amount: number): Spent[] => [
  { millionths: Math.round(amount * 100_000_000), currency: 'EUR' },
];

const model = (name: string, more: Partial<OneModel>): OneModel => ({
  id: name,
  name,
  provider: 'Mistral',
  hostedInEu: true,
  writes: true,
  usedFor: [],
  isBackup: false,
  agents: 0,
  cost: [],
  quietSince: null,
  ...more,
});

const invoiceCheck = { id: 'invoice-check', name: 'Invoice check' };
const work = (name: string, role: string, kind: string, more: Partial<AgentWork>): AgentWork => ({
  agent: name.toLowerCase(),
  name,
  role,
  business: invoiceCheck,
  kind,
  model: 'Mistral Large 3',
  backup: 'Mistral Medium 3.5',
  cost: [],
  ...more,
});

/** R7-Models-NoSuggestions, with some of its rows. */
export const allModels: AllModels = {
  cost: euros(2310),
  models: [
    model('DeepSeek V4 Pro', {
      provider: 'DeepSeek',
      hostedInEu: false,
      usedFor: ['code', 'research'],
      agents: 8,
      cost: euros(390),
    }),
    model('Mistral Large 3', {
      usedFor: ['writing', 'reports'],
      agents: 14,
      cost: euros(980),
    }),
    model('Mistral Medium 3.5', {
      usedFor: ['drafts'],
      isBackup: true,
      agents: 9,
      cost: euros(520),
    }),
    model('Mistral Small 4', { isBackup: true }),
    model('Jev 1.13', { provider: 'TypeSafe', writes: false, cost: euros(0.4) }),
  ],
  providers: [
    { name: 'DeepSeek', inUse: 1, cost: euros(390), quietSince: null, onBackup: 0 },
    { name: 'Mistral', inUse: 3, cost: euros(1500), quietSince: null, onBackup: 0 },
    { name: 'TypeSafe', inUse: 0, cost: euros(0.4), quietSince: null, onBackup: 0 },
  ],
  work: [
    work('Clara', 'Ads manager', 'ad copy', { cost: euros(31) }),
    work('Clara', 'Ads manager', 'ad reports', { model: 'Mistral Small 4', cost: euros(7) }),
    work('Erik', 'Developer', 'code', {
      model: 'DeepSeek V4 Pro',
      backup: 'Mistral Large 3',
      cost: euros(64),
    }),
    work('Paolo', 'Manager', 'reports', { business: { id: 'table-notes', name: 'Table notes' } }),
    work('Victoria', 'Chief', 'checking', { business: null }),
  ],
};

export const noModels: AllModels = { cost: [], models: [], providers: [], work: [] };

const option = (name: string, more: Partial<ModelOption> = {}): ModelOption => ({
  id: name,
  name,
  provider: 'Mistral',
  hostedInEu: true,
  refused: null,
  cost: [],
  wouldCost: null,
  ...more,
});
const costs = (amount: number) => euros(amount)[0] ?? null;

const adCopy: KindOfWork = {
  choice: 'first',
  kind: 'ad copy',
  personalData: false,
  model: 'Mistral Large 3',
  backup: 'Mistral Medium 3.5',
  cost: euros(31),
  undoUntil: null,
  options: [
    option('DeepSeek V4.1 Flash', {
      provider: 'DeepSeek',
      hostedInEu: false,
      wouldCost: costs(7),
    }),
    option('Mistral Large 3', { cost: euros(31), wouldCost: costs(31) }),
    option('Mistral Medium 3.5', { wouldCost: costs(14) }),
    option('Abroad 1', { provider: 'Abroad', refused: 'currency' }),
  ],
};

/** R2-Agent-Model, and one kind of work with personal data. */
export const modelsOfClara: AgentModels = {
  cost: euros(38),
  work: [
    adCopy,
    {
      ...adCopy,
      choice: 'second',
      kind: 'answers to customers',
      personalData: true,
      cost: euros(7),
      options: [
        option('DeepSeek V4.1 Flash', {
          provider: 'DeepSeek',
          hostedInEu: false,
          refused: 'personal-data',
        }),
        option('Mistral Large 3'),
        option('Mistral Medium 3.5'),
        option('Mistral Open 1', { refused: 'personal-data' }),
      ],
    },
  ],
};

/** Has the models of one agent, and changes them as the server does. */
export function choosing({ server, state }: ReturnType<typeof fakeServer>, models: AgentModels) {
  const has = { models, made: 0 };
  let before = new Map<string, KindOfWork>();
  const put = (choice: string, one: KindOfWork) => {
    const all = has.models.work.map((work) => (work.choice === choice ? one : work));
    has.models = { ...has.models, work: all };
  };
  const changed = () =>
    problem(409, 'models-changed', [
      'This has changed meanwhile',
      'Look at it again, then decide.',
    ]);
  server.use(
    http.get('*/api/v1/agents/:id/models', () => HttpResponse.json(has.models)),
    http.put<{ id: string }, { choice: string; model: string; backup: string }>(
      '*/api/v1/agents/:id/models',
      async ({ request }) => {
        const body = await request.json();
        state.asked.push({ path: 'models', body });
        const is = has.models.work.find(({ choice }) => choice === body.choice);
        if (!is) return changed();
        has.made += 1;
        const choice = `made ${String(has.made)}`;
        before = new Map([[choice, is]]);
        const undoUntil = new Date(Date.now() + 600_000).toISOString();
        put(is.choice, { ...is, choice, model: body.model, backup: body.backup, undoUntil });
        return HttpResponse.json(has.models);
      },
    ),
    http.post<{ id: string }, { choice: string }>(
      '*/api/v1/agents/:id/models/undo',
      async ({ request }) => {
        const { choice } = await request.json();
        state.asked.push({ path: 'undo models', body: choice });
        const was = before.get(choice);
        if (!was) return changed();
        put(choice, { ...was, choice: 'back' });
        return HttpResponse.json(has.models);
      },
    ),
  );
  return has;
}
