import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

// Short names for what the server sends about an agent. docs/architecture/api.md says what each means.
export type OneAgent = Schemas['OneAgent'];
export type BriefTask = Schemas['BriefTask'];
export type PermissionLevel = Schemas['PermissionLevel'];
export type Chart = Schemas['Chart'];
export type ChartUnit = Schemas['ChartUnit'];
export type ChartAgent = Schemas['ChartAgent'];

/** One agent. Whether there is one is part of the answer, because a link can be old. */
export const agentQuery = (id: string) =>
  queryOptions({
    queryKey: ['agent', id],
    queryFn: async (): Promise<OneAgent | null> => {
      const answer = await ask(api.GET('/api/v1/agents/{id}', { params: { path: { id } } }));
      return answer.failure === 'not-found' ? null : use(answer);
    },
    retry: false,
    networkMode: 'always',
  });

/** Who reports to whom. */
export const chartQuery = queryOptions({
  queryKey: ['chart'],
  queryFn: async (): Promise<Chart> => use(await ask(api.GET('/api/v1/agents/chart'))),
  retry: false,
  networkMode: 'always',
});

export async function setPermission(id: string, permission: PermissionLevel): Promise<OneAgent> {
  const request = api.PATCH('/api/v1/agents/{id}', {
    params: { path: { id } },
    body: { permission },
  });
  return use(await ask(request));
}

export async function pauseAgent(id: string): Promise<OneAgent> {
  return use(await ask(api.POST('/api/v1/agents/{id}/pause', { params: { path: { id } } })));
}

/** Ends the pause that the owner looked at, and no later one. */
export async function resumeAgent(id: string, pausedAt: string): Promise<OneAgent> {
  const request = api.POST('/api/v1/agents/{id}/resume', {
    params: { path: { id } },
    body: { pausedAt },
  });
  return use(await ask(request));
}
