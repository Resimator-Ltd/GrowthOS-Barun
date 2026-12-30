import { http, HttpResponse } from 'msw';

import type { BusinessPlan } from '../api/business';
import type { fakeServer } from './server';
import { problem } from './server';

/** R2-Biz-Plan. */
export const invoiceCheck: BusinessPlan = {
  id: 'invoice-check',
  name: 'Invoice check',
  industry: { id: 'finance', name: 'Finance tech' },
  launched: true,
  health: 'Good',
  stage: 'Selling',
  running: 'fully',
  agents: 9,
  working: 9,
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
  goal: null,
  teams: [{ id: 'team', name: 'Route day', goal: null, plan: [], wins: [], misses: [] }],
  week: { doneWithProof: 0, sentBack: 0 },
};

/** Has one business, and takes a new goal as the server does. */
export function running({ server, state }: ReturnType<typeof fakeServer>, plan: BusinessPlan) {
  const has = { plan };
  server.use(
    http.get<{ id: string }>('*/api/v1/businesses/:id/plan', ({ params: { id } }) =>
      id === has.plan.id ? HttpResponse.json(has.plan) : problem(404, 'not-found'),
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
