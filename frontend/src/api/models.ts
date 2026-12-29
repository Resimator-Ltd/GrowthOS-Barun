import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

export type AllModels = Schemas['AllModels'];
export type OneModel = Schemas['OneModel'];
export type OneProvider = Schemas['OneProvider'];
export type AgentWork = Schemas['AgentWork'];
export type AgentModels = Schemas['AgentModels'];
export type KindOfWork = Schemas['KindOfWork'];
export type ModelOption = Schemas['ModelOption'];
export type Spent = Schemas['Spent'];

/** Every model with what it does and costs. */
export const modelsQuery = queryOptions({
  queryKey: ['models'],
  queryFn: async (): Promise<AllModels> => use(await ask(api.GET('/api/v1/models'))),
  retry: false,
  networkMode: 'always',
});

const at = (id: string) => ({ params: { path: { id } } });

/** The models of one agent, and the ones that it could have. */
export const agentModelsQuery = (id: string) =>
  queryOptions({
    // By itself, so that a page does not wait for it after it paused an agent.
    queryKey: ['agent-models', id],
    queryFn: async (): Promise<AgentModels> =>
      use(await ask(api.GET('/api/v1/agents/{id}/models', at(id)))),
    retry: false,
    networkMode: 'always',
  });

/** Takes other models for the work that the owner looked at. */
export async function changeModels(
  id: string,
  { choice }: KindOfWork,
  model: string,
  backup: string,
): Promise<AgentModels> {
  const body = { choice, model, backup };
  return use(await ask(api.PUT('/api/v1/agents/{id}/models', { ...at(id), body })));
}

export async function undoModels(id: string, choice: string): Promise<AgentModels> {
  return use(
    await ask(api.POST('/api/v1/agents/{id}/models/undo', { ...at(id), body: { choice } })),
  );
}
