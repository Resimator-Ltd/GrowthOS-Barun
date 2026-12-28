import { queryOptions, useMutation, useQueryClient } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import type { components } from './schema';
import { NoAnswer } from './settings';

export type StopState = components['schemas']['StopState'];

function use(answer: Awaited<ReturnType<typeof ask<StopState>>>): StopState {
  if (answer.failure !== null) throw new NoAnswer(answer.failure);
  if (!answer.data) throw new NoAnswer('no-answer');
  return answer.data;
}

/** The teams that stand still, and how many agents they have. */
export function held({ teams }: StopState) {
  const still = teams.filter(({ stopped }) => stopped);
  return { still, agents: still.reduce((sum, { agents }) => sum + agents, 0) };
}

/** Whether every team stands still. */
export function allStand(state: StopState): boolean {
  return state.stoppedAt !== null && held(state).still.length === state.teams.length;
}

/** Whether some agent still finishes what it does. */
export function isStopping(state: StopState): boolean {
  return state.stoppedAt !== null && state.stopped < held(state).agents;
}

/** How far the stop is, as the server says. */
export const stopQuery = queryOptions({
  queryKey: ['stop-all'],
  queryFn: async () => use(await ask(api.GET('/api/v1/stop-all'))),
  retry: false,
  networkMode: 'always',
  // Whoever comes back later must not read what was true then as if it were true now.
  // Not zero: the library would drop it before the page that asks for it has opened.
  gcTime: 5000,
});

/** Stops everything. It waits for nothing else that the page does. */
export function useStopAll(tell: { onStopped: () => void; onFailed: () => void }) {
  const client = useQueryClient();
  return useMutation({
    networkMode: 'always',
    mutationFn: async () =>
      use(await ask(api.POST('/api/v1/stop-all', { body: { confirm: true } }))),
    // An older answer must not look like one to this.
    onMutate: () => {
      void client.cancelQueries(stopQuery);
    },
    onSuccess: async (state) => {
      // An older answer that is still on its way must not count any more.
      await client.cancelQueries(stopQuery);
      client.setQueryData(stopQuery.queryKey, state);
      tell.onStopped();
    },
    // The stop may have arrived without its answer. The owner hears at once that nobody knows, and does
    // not wait for this question too.
    onError: () => {
      tell.onFailed();
      void client.invalidateQueries(stopQuery);
    },
  });
}

/** Starts one team again, after the stop that the page shows. */
export function useStartTeam(onFailed: (at: number) => void) {
  const client = useQueryClient();
  return useMutation({
    networkMode: 'always',
    mutationFn: async ({ id, stoppedAt }: { id: string; stoppedAt: string }) =>
      use(
        await ask(
          api.POST('/api/v1/teams/{id}/start', {
            params: { path: { id } },
            body: { stoppedAt },
          }),
        ),
      ),
    // Its answer can be older than a stop that was pressed meanwhile, so the server is asked again.
    onSuccess: () => client.invalidateQueries(stopQuery),
    onError: () => {
      onFailed(Date.now());
      void client.invalidateQueries(stopQuery);
    },
  });
}
