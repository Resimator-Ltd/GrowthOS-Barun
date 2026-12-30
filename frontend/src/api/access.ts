import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

export type Access = Schemas['Access'];
export type ModelProvider = Schemas['ModelProvider'];
export type CanConnect = Schemas['CanConnect'];
export type ProviderLimit = Schemas['ProviderLimit'];
export type AiSpent = Schemas['AiSpent'];

/** Who provides the models, and what the AI costs. */
export const accessQuery = queryOptions({
  queryKey: ['access'],
  queryFn: async (): Promise<Access> => use(await ask(api.GET('/api/v1/access'))),
  retry: false,
  networkMode: 'always',
});

/** Tries a key at its provider, and connects the provider when the key is right. */
export async function connectProvider(
  name: string,
  key: string,
  limitCents: number,
): Promise<Access> {
  return use(await ask(api.POST('/api/v1/access/providers', { body: { name, key, limitCents } })));
}

/** Tries another key, and puts it in the place of the old one when it is right. */
export async function replaceKey(id: string, key: string): Promise<Access> {
  const request = api.PUT('/api/v1/access/providers/{id}/key', {
    params: { path: { id } },
    body: { key },
  });
  return use(await ask(request));
}

/** What a provider may cost in a month from now on. */
export async function setLimit(id: string, limitCents: number): Promise<Access> {
  const request = api.PUT('/api/v1/access/providers/{id}/limit', {
    params: { path: { id } },
    body: { limitCents },
  });
  return use(await ask(request));
}
