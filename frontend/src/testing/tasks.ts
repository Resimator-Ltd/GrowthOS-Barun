import { http, HttpResponse } from 'msw';

import type { OneTask, TaskStep } from '../api/tasks';
import { type fakeServer, problem } from './server';

/** Friday 25 December in the frames, seven minutes before Erik is done. */
export const at0958 = new Date('2026-12-25T09:58:00+02:00');
export const at1010 = new Date('2026-12-25T10:10:00+02:00');

const steps = (...states: TaskStep['state'][]): TaskStep[] =>
  [
    ['Read the 3 customer reports', 'Erik'],
    ['Reproduce with 40 scanned invoices', 'Erik'],
    ['Change how the scan is read', 'Erik'],
    ['Run all 214 tests', 'Erik'],
    ['Ship to customers', 'Erik, after Maya checks'],
  ].map(([text = '', who = ''], place) => ({ text, who, state: states[place] ?? 'next' }));

const running: OneTask = {
  id: 'pdf-import',
  title: 'Fix the PDF import for scanned invoices',
  why: 'Three customers reported it this week. Most small firms still scan their invoices.',
  state: 'running',
  question: null,
  round: 1,
  business: { id: 'invoice-check', name: 'Invoice check' },
  isInBusiness: true,
  standsStill: false,
  agent: { id: 'erik', name: 'Erik', role: 'Developer', face: null },
  checker: { id: 'maya', name: 'Maya', role: 'Manager', face: null },
  startedAt: '2026-12-25T09:20:00+02:00',
  finishedAt: null,
  failed: null,
  sentBack: null,
  steps: steps('done', 'done', 'done', 'doing'),
  proof: [
    {
      kind: 'number',
      value: '37 of 40',
      label: 'scanned invoices import',
      source: 'Test report',
      updatedAt: '2026-12-25T09:57:00+02:00',
    },
  ],
  cost: { ai: { cents: 140, currency: 'EUR' }, minutes: 38 },
};

const done: OneTask = {
  ...running,
  state: 'done',
  finishedAt: '2026-12-25T10:05:00+02:00',
  steps: steps('done', 'done', 'done', 'done', 'done'),
  proof: [
    {
      kind: 'number',
      value: '40 of 40',
      label: 'scanned invoices now import',
      source: 'Test report',
      updatedAt: '2026-12-25T10:04:00+02:00',
    },
    {
      kind: 'link',
      label: 'Test report, 214 of 214 passing',
      url: 'https://github.com/example/runs/1',
    },
    {
      kind: 'picture',
      altText: 'Before and after of one scanned invoice',
      url: 'https://files.example/before-and-after.png',
    },
  ],
  cost: { ai: { cents: 140, currency: 'EUR' }, minutes: 45 },
};

/** The task of the frames, as each of them shows it. */
export const tasks = {
  running,
  done,
  failed: {
    ...running,
    state: 'failed',
    finishedAt: '2026-12-25T09:58:00+02:00',
    failed: '3 of 40 scanned invoices still fail, all from one scanner brand.',
    proof: [],
  },
  sentBack: {
    ...done,
    state: 'sentBack',
    sentBack: {
      text: 'Test with Swedish invoices too.',
      at: '2026-12-25T10:10:00+02:00',
      byOwner: true,
      canUndo: true,
    },
  },
} satisfies Record<string, OneTask>;

/** Lets the fake server do with a task what the real one does. */
export function working(fake: ReturnType<typeof fakeServer>, first: OneTask) {
  const { server, state } = fake;
  state.task = structuredClone(first);
  const answer = (path: string, change: (task: OneTask, body: { text?: string }) => OneTask) =>
    http.post<{ id: string }, { round: number; text?: string }>(
      `*/api/v1/tasks/:id/${path}`,
      async ({ request }) => {
        const body = await request.json();
        state.asked.push({ path, body });
        if (!state.task) return problem(404, 'not-found');
        if (body.round !== state.task.round) return moved();
        state.task = change(state.task, body);
        return HttpResponse.json(state.task);
      },
    );
  server.use(
    answer('send-back', (task, { text = '' }) => {
      const at = new Date().toISOString();
      const sentBack = { text, at, byOwner: true, canUndo: true };
      return { ...task, state: 'sentBack', sentBack };
    }),
    answer('undo-send-back', (task) => ({ ...task, state: 'done', sentBack: null })),
    answer('try-again', (task) => ({
      ...task,
      state: 'running',
      round: task.round + 1,
      failed: null,
      finishedAt: null,
    })),
  );
}

export const moved = () =>
  problem(409, 'task-changed', ['This task has moved on', 'Look at it again, then decide.']);
