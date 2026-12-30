import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];

export type BusinessPlan = Schemas['BusinessPlan'];
export type TeamPlan = Schemas['TeamPlan'];
export type PlannedTask = Schemas['PlannedTask'];
export type PlanGoal = Schemas['PlanGoal'];

/** What a business wants to reach, what it does today and what came of it. Null when there is no such
 * business, because a link can be old. */
export const planQuery = (id: string) =>
  queryOptions({
    queryKey: ['plan', id],
    queryFn: async (): Promise<BusinessPlan | null> => {
      const answer = await ask(
        api.GET('/api/v1/businesses/{id}/plan', { params: { path: { id } } }),
      );
      return answer.failure === 'not-found' ? null : use(answer);
    },
    retry: false,
    networkMode: 'always',
  });

/** Its agents begin nothing new. */
export async function pauseBusiness(id: string): Promise<BusinessPlan> {
  const request = api.POST('/api/v1/businesses/{id}/pause', { params: { path: { id } } });
  return use(await ask(request));
}

/** Ends the pause that began then, and no newer one. */
export async function resumeBusiness(id: string, pausedAt: string): Promise<BusinessPlan> {
  const request = api.POST('/api/v1/businesses/{id}/resume', {
    params: { path: { id } },
    body: { pausedAt },
  });
  return use(await ask(request));
}

/** Each of its agents reads it with the next step. */
export async function setFocus(id: string, text: string): Promise<BusinessPlan> {
  const request = api.PUT('/api/v1/businesses/{id}/focus', {
    params: { path: { id } },
    body: { text },
  });
  return use(await ask(request));
}

/** Takes back this focus, and no newer one. */
export async function undoFocus(id: string, focus: string): Promise<BusinessPlan> {
  const request = api.POST('/api/v1/businesses/{id}/focus/undo', {
    params: { path: { id } },
    body: { focus },
  });
  return use(await ask(request));
}

export async function setGoal(id: string, text: string, target: number): Promise<BusinessPlan> {
  const request = api.PUT('/api/v1/businesses/{id}/goal', {
    params: { path: { id } },
    body: { text, target },
  });
  return use(await ask(request));
}
