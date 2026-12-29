import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

export type Access = Schemas['Access'];
export type ModelProvider = Schemas['ModelProvider'];
export type AiSpent = Schemas['AiSpent'];

/** Who provides the models, and what the AI costs. */
export const accessQuery = queryOptions({
  queryKey: ['access'],
  queryFn: async (): Promise<Access> => use(await ask(api.GET('/api/v1/access'))),
  retry: false,
  networkMode: 'always',
});
