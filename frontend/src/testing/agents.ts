import { http, HttpResponse } from 'msw';

import type { OneAgent, PermissionLevel } from '../api/agents';
import { type fakeServer, problem } from './server';

/** Friday 25 December at 10:15, as in the frames. */
export const at1015 = new Date('2026-12-25T10:15:00+02:00');

const working: OneAgent = {
  id: 'clara',
  name: 'Clara',
  role: 'Ads manager',
  face: null,
  business: { id: 'invoice-check', name: 'Invoice check' },
  team: 'Marketing',
  since: '2026-10-02T09:00:00+03:00',
  state: 'working',
  pausedAt: null,
  businessPaused: false,
  question: null,
  task: {
    id: 'headline',
    title: 'Test a new headline on search ads',
    startedAt: '2026-12-25T09:40:00+02:00',
  },
  stuck: null,
  permission: 'ask',
  tasksWithProof: 61,
  tasks: [
    {
      id: 'headline',
      title: 'Test a new headline on search ads',
      state: 'running',
      startedAt: '2026-12-25T09:40:00+02:00',
      finishedAt: null,
      proof: null,
    },
    {
      id: 'move',
      title: 'Move €60 from social to search',
      state: 'done',
      startedAt: '2026-12-24T09:00:00+02:00',
      finishedAt: '2026-12-24T11:00:00+02:00',
      proof: 'ad account report',
    },
    {
      id: 'report',
      title: 'Weekly ad report',
      state: 'done',
      startedAt: '2026-12-21T09:00:00+02:00',
      finishedAt: '2026-12-21T10:00:00+02:00',
      proof: '4 customers, €447 spent',
    },
  ],
  learned: [
    {
      id: 'search',
      text: 'Bookkeepers search, they do not scroll',
      source: 'From 30 days of social ads with no customers',
    },
  ],
  checker: { id: 'maya', name: 'Maya', role: 'Manager', face: null },
};

/** Clara, as each frame shows her. */
export const agents = {
  working,
  waiting: {
    ...working,
    state: 'waiting',
    question: {
      id: 'ad-budget',
      question: 'Raise the ad budget from €450 to €600?',
      recommendation: 'Raise search ads from €450 to €600 a month, starting today.',
    },
  },
  stuck: {
    ...working,
    state: 'stuck',
    task: null,
    stuck: { task: 'headline', why: 'Google Ads asks for a new sign-in.' },
  },
  paused: { ...working, state: 'paused', pausedAt: '2026-12-25T10:20:00+02:00' },
} satisfies Record<string, OneAgent>;

/** Lets the fake server do with an agent what the real one does. */
export function employing(fake: ReturnType<typeof fakeServer>, first: OneAgent) {
  const { server, state } = fake;
  state.agent = structuredClone(first);
  const answer = (path: string, change: (agent: OneAgent) => OneAgent) => () => {
    state.asked.push({ path, body: null });
    if (state.agent) state.agent = change(state.agent);
    return HttpResponse.json(state.agent);
  };
  server.use(
    http.patch<{ id: string }, { permission: PermissionLevel }>(
      '*/api/v1/agents/:id',
      async ({ request }) => {
        const body = await request.json();
        state.asked.push({ path: 'permission', body });
        if (state.agent) state.agent = { ...state.agent, ...body };
        return HttpResponse.json(state.agent);
      },
    ),
    http.post(
      '*/api/v1/agents/:id/pause',
      answer('pause', (agent) => ({
        ...agent,
        state: 'paused',
        pausedAt: new Date().toISOString(),
      })),
    ),
    http.post<{ id: string }, { pausedAt: string }>(
      '*/api/v1/agents/:id/resume',
      async ({ request }) => {
        const body = await request.json();
        state.asked.push({ path: 'resume', body });
        if (!state.agent) return problem(404, 'not-found');
        if (state.agent.pausedAt !== null && state.agent.pausedAt !== body.pausedAt) {
          return problem(409, 'paused-again', ['There is a newer pause', 'Look at it again.']);
        }
        state.agent = { ...state.agent, state: 'working', pausedAt: null };
        return HttpResponse.json(state.agent);
      },
    ),
  );
}
