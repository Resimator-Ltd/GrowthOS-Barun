import { http, HttpResponse } from 'msw';

import type { AskPage, NewQuestion, Talk, TalkLine, WrittenTask } from '../api/asking';
import { type fakeServer, problem } from './server';

const victoria = { name: 'Victoria', role: 'Chief', face: null };
const clara = { name: 'Clara', role: 'Ads manager', face: null };

export const page: AskPage = {
  chief: { id: 'victoria', name: 'Victoria', role: 'Chief', about: null },
  others: [{ id: 'maya', name: 'Maya', role: 'Manager', about: 'Invoice check' }],
  lately: [
    { id: 'today', question: 'What needs me today?', askedAt: '2026-12-25T08:50:00+02:00' },
    { id: 'late', question: 'Why is Table notes late?', askedAt: '2026-12-24T16:00:00+02:00' },
  ],
};

const line = (
  who: TalkLine['who'],
  kind: TalkLine['kind'],
  text: string,
  at = '10:16',
): TalkLine => ({ who, kind, text, at: `2026-12-25T${at}:00+02:00` });

const ads = line(
  null,
  'question',
  'Which ads brought paying customers to Invoice check this month?',
);
const steps = [
  line(victoria, 'step', 'Clara knows this best, and looks it up now.'),
  line(clara, 'step', 'Looking through the records of Growth OS'),
];

/** The frames of R3-Ask. The last question has the id "ads". */
export const talks = {
  looking: {
    id: 'ads',
    state: 'looking',
    to: null,
    lines: [ads, ...steps],
    sources: [],
    task: null,
  },
  answered: {
    id: 'ads',
    state: 'answered',
    to: null,
    lines: [
      ads,
      ...steps,
      line(
        clara,
        'answer',
        "Search ads brought 4 paying customers for €447, about €112 each. Social ads brought none for €190. One customer came from Martin's letters and one from a friend of a customer.",
        '10:17',
      ),
    ],
    sources: [
      {
        label: 'Google Ads, December',
        url: 'https://ads.example/december',
        updatedAt: '2026-12-25T09:40:00+02:00',
      },
      {
        label: 'Stripe, new customers in December',
        url: null,
        updatedAt: '2026-12-24T10:02:00+02:00',
      },
    ],
    task: null,
  },
  unknown: {
    id: 'ads',
    state: 'unknown',
    to: null,
    lines: [
      line(null, 'question', 'How many of our customers also use a competitor?'),
      line(
        victoria,
        'answer',
        'Nobody here knows. We have never asked customers that, and no tool we use records it.',
        '10:17',
      ),
      line(
        victoria,
        'answer',
        'Sofia could ask the next ten customers who write to support. That takes about a week and costs nothing.',
        '10:17',
      ),
    ],
    sources: [],
    task: null,
  },
  failed: {
    id: 'ads',
    state: 'failed',
    to: 'maya',
    lines: [ads, line(null, 'failure', 'No AI model is set for this work.', '10:17')],
    sources: [],
    task: null,
  },
} satisfies Record<string, Talk>;

/** R3-Ask-Task: the answer of the talk "ads", turned into a task. Its talk has the id "task". */
export function turned(task: Partial<WrittenTask> & Pick<WrittenTask, 'state'>): Talk {
  const title = 'Stop the social ads and move €190 to search ads';
  const isWritten = task.state !== 'writing' && task.state !== 'failed';
  const state = isWritten ? 'answered' : task.state === 'failed' ? 'failed' : 'looking';
  const why = 'No AI model is set for this work.';
  return {
    ...talks.answered,
    id: 'task',
    state,
    lines: [
      ...talks.answered.lines,
      ...(isWritten ? [line(clara, 'task', title, '10:18')] : []),
      ...(task.state === 'failed' ? [line(null, 'failure', why, '10:18')] : []),
    ],
    task: {
      from: 'ads',
      who: clara,
      title: isWritten ? title : null,
      needs: isWritten ? ['money'] : [],
      question: task.state === 'asked' || task.state === 'agreed' ? 'social-ads' : null,
      task: task.state === 'started' ? 'pdf-import' : null,
      ...task,
    },
  };
}

/** The server has these agents and this talk, and takes questions. */
export function answering(fake: ReturnType<typeof fakeServer>, known: AskPage, talk?: Talk) {
  const now = { page: known, talk: talk ?? null };
  fake.server.use(
    http.get('*/api/v1/ask', () => HttpResponse.json(now.page)),
    http.get<{ id: string }>('*/api/v1/ask/:id', ({ params: { id } }) =>
      now.talk?.id === id ? HttpResponse.json(now.talk) : problem(404, 'not-found'),
    ),
    http.post<{ id: string }>('*/api/v1/ask/:id/task', ({ params: { id } }) => {
      fake.state.asked.push({ path: `task ${id}`, body: null });
      now.talk = turned({ state: 'writing' });
      return HttpResponse.json(now.talk);
    }),
    http.post('*/api/v1/ask', async ({ request }) => {
      const body = (await request.json()) as NewQuestion;
      fake.state.asked.push({ path: 'ask', body });
      const before = body.after === null ? [] : (now.talk?.lines ?? []);
      now.talk = {
        id: 'new',
        state: 'looking',
        to: body.to,
        lines: [...before, line(null, 'question', body.text)],
        sources: [],
        task: null,
      };
      return HttpResponse.json(now.talk);
    }),
  );
  return now;
}

const isLucky = line(null, 'question', 'What if the two new customers were a lucky week?');

/** The frame R1-Question-AskBack. */
export const askedBack = {
  id: 'lucky',
  state: 'answered',
  to: 'clara',
  lines: [
    isLucky,
    line(clara, 'step', 'Looking through the records of Growth OS'),
    line(
      clara,
      'answer',
      'Over eight weeks it is 6 customers for €680, so €113 each. Two weeks alone would be too few to trust.',
    ),
  ],
  sources: [
    {
      label: 'Google Ads, the last eight weeks',
      url: null,
      updatedAt: '2026-12-25T09:40:00+02:00',
    },
  ],
  task: null,
} satisfies Talk;

/** The server takes what the owner asks about a question, and has this talk about it. */
export function answeringBack(fake: ReturnType<typeof fakeServer>, talk?: Talk) {
  const now: { talk: Talk | null } = { talk: talk ?? null };
  fake.server.use(
    http.get('*/api/v1/questions/:id/ask', () => HttpResponse.json(now)),
    http.post<{ id: string }>('*/api/v1/questions/:id/ask', async ({ params: { id }, request }) => {
      const { text } = (await request.json()) as { text: string };
      fake.state.asked.push({ path: `ask about ${id}`, body: text });
      now.talk = {
        id: 'new',
        state: 'looking',
        to: 'clara',
        lines: [...(now.talk?.lines ?? []), line(null, 'question', text)],
        sources: [],
        task: null,
      };
      return HttpResponse.json(now.talk);
    }),
  );
  return now;
}
