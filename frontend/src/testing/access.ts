import type { Access } from '../api/access';
import { euros } from './models';

const parts = (amount: number) => Math.round(amount * 100_000_000);

/** R7-Access, as far as it is built. */
export const access: Access = {
  providers: [
    {
      name: 'DeepSeek',
      hosted: 'outside-eu',
      inUse: 2,
      cost: euros(570),
      lastUsedAt: '2026-12-25T08:12:00Z',
    },
    {
      name: 'Mistral',
      hosted: 'in-eu',
      inUse: 3,
      cost: euros(1740),
      lastUsedAt: '2026-12-25T08:14:00Z',
    },
    {
      name: 'TypeSafe',
      hosted: 'both',
      inUse: 1,
      cost: euros(0.4),
      lastUsedAt: '2026-12-24T12:10:00Z',
    },
  ],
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

export const nothingYet: Access = {
  providers: [],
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
