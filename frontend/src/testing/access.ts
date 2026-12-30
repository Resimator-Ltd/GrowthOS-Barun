import type { Access, ModelProvider, ProviderLimit } from '../api/access';
import { euros } from './models';

const parts = (amount: number) => Math.round(amount * 100_000_000);

const limitOf = (spent: number, limit: number): ProviderLimit => ({
  cents: limit * 100,
  millionths: parts(spent),
  stands: 'below',
  question: null,
  withBackup: 0,
  withoutBackup: 0,
});

/** R7-Access, as far as it is built. */
export const access: Access = {
  providers: [
    {
      id: '00000000-0000-4000-8000-000000000001',
      name: 'DeepSeek',
      connected: true,
      keySavedAt: '2026-10-02T09:00:00Z',
      hosted: 'outside-eu',
      inUse: 2,
      cost: euros(570),
      lastUsedAt: '2026-12-25T08:12:00Z',
      agents: 16,
      currency: 'EUR',
      limit: limitOf(570, 800),
    },
    {
      id: '00000000-0000-4000-8000-000000000002',
      name: 'Mistral',
      connected: true,
      keySavedAt: '2026-10-02T09:00:00Z',
      hosted: 'in-eu',
      inUse: 3,
      cost: euros(1740),
      lastUsedAt: '2026-12-25T08:14:00Z',
      agents: 38,
      currency: 'EUR',
      limit: limitOf(1740, 2200),
    },
    {
      id: '00000000-0000-4000-8000-000000000003',
      name: 'TypeSafe',
      connected: true,
      keySavedAt: '2026-10-02T09:00:00Z',
      hosted: 'both',
      inUse: 1,
      cost: euros(0.4),
      lastUsedAt: '2026-12-24T12:10:00Z',
      agents: 46,
      currency: 'EUR',
      limit: limitOf(0.4, 20),
    },
  ],
  canConnect: [],
  spent: [
    {
      currency: 'EUR',
      millionths: parts(2310),
      limitCents: 300_000,
      groups: [
        { group: 'businesses', agents: 30, millionths: parts(1510) },
        { group: 'shared-teams', agents: 11, millionths: parts(620) },
        { group: 'headquarters', agents: 5, millionths: parts(180) },
      ],
    },
  ],
  perTask: euros(0.84),
  perTaskBefore: euros(0.91),
};

/** R7-Access-Provider-Limit: DeepSeek is at its limit, and an agent asked for more. */
export function atItsLimit(more: Partial<ProviderLimit> = {}): Access {
  const reached = (one: ModelProvider): ModelProvider => ({
    ...one,
    cost: euros(800),
    limit: {
      ...limitOf(800, 800),
      stands: 'reached',
      question: '00000000-0000-4000-8000-0000000000a1',
      withBackup: 14,
      ...more,
    },
  });
  return {
    ...access,
    providers: access.providers.map((one) => (one.name === 'DeepSeek' ? reached(one) : one)),
  };
}

export const nothingYet: Access = {
  providers: [],
  canConnect: [{ name: 'Mistral', hosted: 'eu-and-efta', currency: 'EUR' }],
  spent: [
    {
      currency: 'EUR',
      millionths: 0,
      limitCents: null,
      groups: [{ group: 'headquarters', agents: 1, millionths: 0 }],
    },
  ],
  perTask: null,
  perTaskBefore: null,
};
