import { http, HttpResponse } from 'msw';

import type { BusinessPlan } from '../api/business';
import type { fakeServer } from './server';
import { problem } from './server';

type Member = BusinessPlan['now']['team'][number];
const member = (
  name: string,
  role: string,
  state: Member['state'],
  task: string | null,
): Member => ({ id: name.toLowerCase(), name, role, face: null, state, task });

/** R2-Biz-Now-Plain and R2-Biz-Plan. */
export const invoiceCheck: BusinessPlan = {
  id: 'invoice-check',
  name: 'Invoice check',
  industry: { id: 'finance', name: 'Finance tech' },
  launched: true,
  health: 'Good',
  stage: 'Selling',
  running: 'fully',
  paused: false,
  agents: 5,
  working: 5,
  now: {
    line: 'Finds mistakes in supplier invoices.',
    pausedAt: null,
    decision: {
      text: 'A shared login by Friday',
      decidedAt: '2026-12-24T16:00:00+02:00',
    },
    focus: null,
    team: [
      member('Maya', 'Manager', 'working', 'Plan next week'),
      member('Erik', 'Developer', 'working', 'Fix the PDF import'),
      member('Clara', 'Ads manager', 'waiting', 'Test a new headline'),
      member('Martin', 'Outreach', 'working', 'Write to 12 bookkeepers'),
      member('Sofia', 'Support', 'idle', null),
    ],
  },
  goal: {
    text: 'Paying customers by 31 January',
    target: 20,
    reached: { amount: 14, source: 'Stripe', updatedAt: '2026-12-25T09:50:00+02:00' },
  },
  teams: [
    {
      id: 'development',
      name: 'Development',
      goal: {
        text: 'Import works for 9 of 10 PDF types',
        target: 9,
        reached: { amount: 8, source: 'GitHub', updatedAt: '2026-12-25T09:00:00+02:00' },
      },
      plan: [
        {
          id: 'pdf',
          text: 'Fix the PDF import for scanned invoices',
          who: 'Erik',
          state: 'doing',
        },
        { id: 'login', text: 'One login for a chain of cafés', who: 'Erik', state: 'next' },
      ],
      wins: [{ text: 'Import time fell from 14 to 6 seconds.', task: 'faster' }],
      misses: [
        {
          text: 'The first fix broke Swedish invoices.',
          learned: 'test with one invoice from each country first.',
        },
      ],
    },
    {
      id: 'sales',
      name: 'Outreach and sales',
      goal: { text: 'Talks with buyers this week', target: 8, reached: null },
      plan: [{ id: 'trials', text: 'Follow up 3 trials', who: 'Martin', state: 'done' }],
      wins: [],
      misses: [],
    },
  ],
  week: { doneWithProof: 61, sentBack: 1 },
};

/** R2-Biz-NoPlan. */
export const routeDay: BusinessPlan = {
  ...invoiceCheck,
  id: 'route-day',
  name: 'Route day',
  industry: { id: 'transport', name: 'Transport' },
  launched: false,
  health: 'Act',
  stage: 'Validating',
  running: 'none',
  agents: 2,
  working: 2,
  now: { line: null, pausedAt: null, decision: null, focus: null, team: [] },
  goal: null,
  teams: [{ id: 'team', name: 'Route day', goal: null, plan: [], wins: [], misses: [] }],
  week: { doneWithProof: 0, sentBack: 0 },
};

/** R2-Biz-Paused-Plain. */
export const pausedAt = (plan: BusinessPlan, time: string): BusinessPlan => ({
  ...plan,
  paused: true,
  working: 0,
  now: {
    ...plan.now,
    pausedAt: time,
    team: plan.now.team.map((one) => ({ ...one, state: 'paused' })),
  },
});

/** Has one business, and takes a new goal as the server does. */
export function running({ server, state }: ReturnType<typeof fakeServer>, plan: BusinessPlan) {
  const has = { plan };
  server.use(
    http.get<{ id: string }>('*/api/v1/businesses/:id/plan', ({ params: { id } }) =>
      id === has.plan.id ? HttpResponse.json(has.plan) : problem(404, 'not-found'),
    ),
    http.post<{ id: string }>('*/api/v1/businesses/:id/pause', ({ params: { id } }) => {
      state.asked.push({ path: `pause ${id}`, body: null });
      has.plan = pausedAt(has.plan, new Date().toISOString());
      return HttpResponse.json(has.plan);
    }),
    http.post<{ id: string }>(
      '*/api/v1/businesses/:id/resume',
      async ({ params: { id }, request }) => {
        state.asked.push({ path: `resume ${id}`, body: await request.json() });
        const { team } = invoiceCheck.now;
        const { agents: working } = has.plan;
        has.plan = {
          ...has.plan,
          paused: false,
          working,
          now: { ...has.plan.now, pausedAt: null, team },
        };
        return HttpResponse.json(has.plan);
      },
    ),
    http.put<{ id: string }, { text: string }>(
      '*/api/v1/businesses/:id/focus',
      async ({ params: { id }, request }) => {
        const { text } = await request.json();
        state.asked.push({ path: `focus ${id}`, body: { text } });
        const undoUntil = new Date(Date.now() + 10 * 60_000).toISOString();
        const focus = { id: text, text, undoUntil };
        has.plan = { ...has.plan, now: { ...has.plan.now, focus } };
        return HttpResponse.json(has.plan);
      },
    ),
    http.post<{ id: string }>(
      '*/api/v1/businesses/:id/focus/undo',
      async ({ params: { id }, request }) => {
        state.asked.push({ path: `undo focus ${id}`, body: await request.json() });
        has.plan = { ...has.plan, now: { ...has.plan.now, focus: null } };
        return HttpResponse.json(has.plan);
      },
    ),
    http.put<{ id: string }, { text: string; target: number }>(
      '*/api/v1/businesses/:id/goal',
      async ({ params: { id }, request }) => {
        const { text, target } = await request.json();
        state.asked.push({ path: `goal ${id}`, body: { text, target } });
        const { goal } = has.plan;
        const reached = goal?.text === text ? goal.reached : null;
        has.plan = { ...has.plan, goal: { text, target, reached } };
        return HttpResponse.json(has.plan);
      },
    ),
  );
  return has;
}
