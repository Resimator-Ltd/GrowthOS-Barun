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

export async function setGoal(id: string, text: string, target: number): Promise<BusinessPlan> {
  const request = api.PUT('/api/v1/businesses/{id}/goal', {
    params: { path: { id } },
    body: { text, target },
  });
  return use(await ask(request));
}
