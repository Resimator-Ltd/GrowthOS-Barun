import { http, HttpResponse } from 'msw';

import type { MemoryPage, OneMemory } from '../api/memory';
import type { fakeServer } from './server';
import { problem } from './server';

const memory = (
  id: string,
  kind: OneMemory['kind'],
  text: string,
  [label, date]: [string, string],
  more: { by?: [string, string]; usedBy?: OneMemory['usedBy']; url?: string } = {},
): OneMemory => ({
  id,
  kind,
  text,
  source: {
    label,
    date,
    url: more.url ?? null,
    by: more.by ? { name: more.by[0], role: more.by[1] } : null,
  },
  usedBy: more.usedBy ?? { kind: 'all', name: null },
  isRule: false,
});

/** What the owner allowed with "Always do this" (F33). */
export const rule: OneMemory = {
  ...memory(
    'rule',
    'you',
    'Let Clara move up to €150 a month between ad channels without asking.',
    ['Your answer to Clara (Ads manager)', '2026-12-25T09:55:00+02:00'],
    { usedBy: { kind: 'agent', name: 'Clara' } },
  ),
  isRule: true,
};

/** R7-Memory. */
export const known: MemoryPage = {
  all: [
    memory(
      'country',
      'lesson',
      'Test one invoice from each country',
      ['You wrote it on a task', '2026-12-25T09:50:00+02:00'],
      {
        usedBy: { kind: 'business', name: 'Invoice check' },
      },
    ),
    memory(
      'ask',
      'method',
      'Ask what buyers use today before building',
      ['From 12 talks with buyers', '2026-12-25T09:30:00+02:00'],
      {
        by: ['Rosa', 'Manager'],
        usedBy: { kind: 'role', name: 'Manager' },
      },
    ),
    memory(
      'day',
      'fact',
      'App store review takes about one day',
      ['Google approved Table notes in 26 hours', '2026-12-24T16:00:00+02:00'],
      {
        by: ['Paolo', 'Manager'],
        url: 'https://example.com/review',
      },
    ),
    memory('weeks', 'fact', 'App store review takes three weeks', [
      'You said so in the morning call',
      '2026-12-21T09:00:00+02:00',
    ]),
    memory(
      'search',
      'lesson',
      'Bookkeepers search, they do not scroll',
      ['From 30 days of social ads with no customers', '2026-12-18T12:00:00+02:00'],
      {
        by: ['Clara', 'Ads manager'],
        usedBy: { kind: 'agent', name: 'Clara' },
      },
    ),
    memory('avoid', 'you', 'You would rather avoid health and staffing', [
      'Your answer to Karin (Judge)',
      '2025-11-02T10:00:00+02:00',
    ]),
  ],
  conflicts: [],
  deleted: [],
};

export const disagreeing: MemoryPage = { ...known, conflicts: [['weeks', 'day']] };

export const nothingKnown: MemoryPage = { all: [], conflicts: [], deleted: [] };

const UNDO_UNTIL = '2027-01-01T10:15:00+02:00';

/** Remembers, as the server does. */
export function remembering({ server, state }: ReturnType<typeof fakeServer>) {
  const say = (path: string, body: unknown = null) => state.asked.push({ path, body });
  const there = (id: string) => state.memory.all.some((one) => one.id === id);
  const page = () => HttpResponse.json(state.memory);
  const remove = (id: string) => {
    const gone = state.memory.all.find((one) => one.id === id);
    if (!gone) return;
    // A rule comes back only as a note that says so (F33).
    const note = gone.isRule
      ? { ...gone, id: `note of ${id}`, text: `No longer a rule: ${gone.text}`, isRule: false }
      : gone;
    taken.set(note.id, note);
    state.memory = {
      ...state.memory,
      all: state.memory.all.filter((one) => one.id !== id),
      conflicts: state.memory.conflicts.filter((pair) => !pair.includes(id)),
      deleted: [{ id: note.id, text: note.text, undoUntil: UNDO_UNTIL }, ...state.memory.deleted],
    };
  };
  const taken = new Map<string, OneMemory>();
  const isOpen = (one: string, other: string) =>
    state.memory.conflicts.some((pair) => pair.includes(one) && pair.includes(other));
  const changed = () =>
    problem(409, 'memory-changed', [
      'This has changed meanwhile',
      'Look at it again, then decide.',
    ]);
  server.use(
    http.patch<{ id: string }, { text: string }>(
      '*/api/v1/memory/:id',
      async ({ params: { id }, request }) => {
        const { text } = await request.json();
        say(`correct ${id}`, text);
        if (!there(id)) return problem(404, 'not-found');
        const all = state.memory.all.map((one) => (one.id === id ? { ...one, text } : one));
        state.memory = { ...state.memory, all };
        return page();
      },
    ),
    http.delete<{ id: string }>('*/api/v1/memory/:id', ({ params: { id } }) => {
      say(`delete ${id}`);
      remove(id);
      return page();
    }),
    http.post<{ id: string }>('*/api/v1/memory/:id/restore', ({ params: { id } }) => {
      say(`restore ${id}`);
      const back = taken.get(id);
      if (!back) {
        return problem(409, 'undo-over', [
          'This can no longer be undone',
          'A memory can come back for 7 days.',
        ]);
      }
      state.memory = {
        ...state.memory,
        all: [back, ...state.memory.all],
        deleted: state.memory.deleted.filter((one) => one.id !== id),
      };
      return page();
    }),
    http.post<{ id: string }, { other: string }>(
      '*/api/v1/memory/:id/right',
      async ({ params: { id }, request }) => {
        const { other } = await request.json();
        say(`right ${id}`, other);
        if (!isOpen(id, other)) return changed();
        remove(other);
        return page();
      },
    ),
    http.post<{ id: string }, { other: string }>(
      '*/api/v1/memory/:id/both-right',
      async ({ params: { id }, request }) => {
        const { other } = await request.json();
        say(`both ${id}`, other);
        if (!isOpen(id, other)) return changed();
        const conflicts = state.memory.conflicts.filter(
          (pair) => !(pair.includes(id) && pair.includes(other)),
        );
        state.memory = { ...state.memory, conflicts };
        return page();
      },
    ),
  );
}
