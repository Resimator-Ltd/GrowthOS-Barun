import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { MemoryPage } from '../../api/memory';
import { disagreeing, known, nothingKnown, remembering } from '../../testing/memory';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: new Date('2026-12-25T10:15:00+02:00'), shouldAdvanceTime: true });
  remembering(fake);
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const rows = () =>
  within(screen.getByRole('list', { name: /^(Latest|Search results)$/ }))
    .getAllByRole('listitem')
    .map((row) => [...row.querySelectorAll('p')].map((line) => line.textContent.trim()));
const texts = () => rows().map(([text]) => text);
const row = (text: string) => {
  const found = screen.getAllByRole('listitem').find((one) => one.textContent.includes(text));
  if (!found) throw new Error(`no ${text}`);
  return within(found);
};
const look = (letters: string) => {
  fireEvent.change(screen.getByRole('searchbox', { name: 'Search memory' }), {
    target: { value: letters },
  });
};
/** Opens the menu of one memory and picks from it. */
const pick = async (text: string, item: string) => {
  fireEvent.click(row(text).getByRole('button', { name: `More for: ${text}` }));
  fireEvent.click(await screen.findByRole('menuitem', { name: item }));
  await pass(600);
};
const dialog = (name: string) => within(screen.getByRole('dialog', { name }));

async function open(page: MemoryPage = known) {
  state.memory = page;
  const opened = renderAt('/memory');
  await screen.findByText('What the company knows, and where each thing came from.');
  await pass(600);
  return opened;
}

const WEEKS = 'App store review takes three weeks';
const DAY = 'App store review takes about one day';

test('R7-Memory: every line names its source and who uses it', async () => {
  await open();
  expect(rows()).toEqual([
    [
      'Test one invoice from each country',
      'You wrote it on a task, 25 December.',
      'Everyone in Invoice check',
    ],
    [
      'Ask what buyers use today before building',
      'From 12 talks with buyers. Written by Rosa (Manager), 25 December.',
      'Every manager',
    ],
    [
      DAY,
      'Google approved Table notes in 26 hours. Written by Paolo (Manager), 24 December.',
      'Everyone',
    ],
    [WEEKS, 'You said so in the morning call, 21 December.', 'Everyone'],
    [
      'Bookkeepers search, they do not scroll',
      'From 30 days of social ads with no customers. Written by Clara (Ads manager), 18 December.',
      'Only Clara',
    ],
    [
      'You would rather avoid health and staffing',
      'Your answer to Karin (Judge), 2 November 2025.',
      'Everyone',
    ],
  ]);
  expect(row(WEEKS).getByText('Fact')).toBeTruthy();
  expect(row('You would rather').getByText('About you')).toBeTruthy();
  const link = row(DAY).getByRole('link');
  expect(link.getAttribute('href')).toBe('https://example.com/review');
  screen.getByText('Private stays private');
  screen.getByText('Nothing from the private side is kept here.');
  // What has no source yet, and what comes in phase 3.
  for (const later of [
    'Lessons agents use most',
    'Add',
    'The team',
    'Two facts disagree',
    'Deleted',
  ]) {
    expect(screen.queryByText(later)).toBeNull();
  }
});

test('the kinds are counted, and one of them can be looked at', async () => {
  await open();
  const kinds = within(screen.getByRole('group', { name: 'Kind' }));
  expect(kinds.getAllByRole('button').map((one) => one.textContent)).toEqual([
    'All 6',
    'About you 1',
    'Facts 2',
    'Events 0',
    'Methods 1',
    'Lessons 2',
  ]);
  press('Facts 2');
  expect(texts()).toEqual([DAY, WEEKS]);
  press('Events 0');
  screen.getByText('Nothing of this kind yet.');
});

test('R7-Memory-Search: it finds words, sources and who wrote it', async () => {
  await open();
  look('app store');
  screen.getByRole('heading', { level: 2, name: 'Search results' });
  screen.getByText('2 results for "app store".');
  expect(texts()).toEqual([DAY, WEEKS]);
  look(' CLARA ');
  expect(texts()).toEqual(['Bookkeepers search, they do not scroll']);
  screen.getByText('1 result for "CLARA".');
  look('morning call');
  expect(texts()).toEqual([WEEKS]);
  look('zebra');
  screen.getByText('Nothing in memory matches "zebra"');
  press('Clear the search');
  expect(texts()).toHaveLength(6);
  expect(document.activeElement).toBe(screen.getByRole('searchbox'));
});

test('R7-Memory-Empty: it says how memory fills', async () => {
  await open(nothingKnown);
  screen.getByText('Nothing remembered yet');
  screen.getByText('Memory fills as you answer questions, make decisions and correct agents.');
  expect(screen.queryByRole('searchbox')).toBeNull();
});

test('R7-Memory-Conflict: the one that is right stays, and Undo brings the other back', async () => {
  await open(disagreeing);
  screen.getByRole('heading', { level: 2, name: 'Two facts disagree' });
  screen.getByText('Agents will not use either until you say which is right.');
  const right = screen.getAllByRole('button', { name: /^This one is right/ });
  expect(right.map((one) => one.getAttribute('aria-label'))).toEqual([
    `This one is right: ${WEEKS}`,
    `This one is right: ${DAY}`,
  ]);
  press(`This one is right: ${DAY}`);
  await screen.findByText('Settled. The other one is deleted.');
  expect(state.asked).toEqual([{ path: 'right day', body: null }]);
  expect(screen.queryByText('Two facts disagree')).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole('main'));
  await pass(600);
  press('Undo');
  await vi.waitFor(() => {
    expect(state.asked).toContainEqual({ path: 'restore weeks', body: null });
  });
});

test('both can be right', async () => {
  await open(disagreeing);
  press('Both are right');
  await screen.findByText('Settled. Agents use both.');
  expect(state.asked).toEqual([{ path: 'both weeks', body: 'day' }]);
  expect(texts()).toHaveLength(6);
});

test('three facts that disagree are asked about in pairs', async () => {
  await open({
    ...known,
    conflicts: [
      ['weeks', 'day'],
      ['search', 'day'],
    ],
  });
  expect(screen.getAllByRole('heading', { name: 'Two facts disagree' })).toHaveLength(2);
});

test('R7-Memory-Correct: other words count at once', async () => {
  await open();
  await pick(WEEKS, 'Correct');
  const asks = dialog('Correct this');
  asks.getByText('The old wording is kept in the history, with the date you changed it.');
  const words = asks.getByRole<HTMLTextAreaElement>('textbox', { name: 'What is true' });
  expect(words.value).toBe(WEEKS);
  fireEvent.change(words, { target: { value: '  ' } });
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await asks.findByText('Say what is true.');
  expect(state.asked).toEqual([]);
  fireEvent.change(words, { target: { value: 'Apple takes three weeks' } });
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await screen.findByText('Saved. Agents use the new words.');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(texts()).toContain('Apple takes three weeks');
  expect(state.asked).toEqual([{ path: 'correct weeks', body: 'Apple takes three weeks' }]);
});

test('what was written stays when it did not arrive', async () => {
  await open();
  await pick(WEEKS, 'Correct');
  const asks = dialog('Correct this');
  const words = asks.getByRole<HTMLTextAreaElement>('textbox', { name: 'What is true' });
  fireEvent.change(words, { target: { value: 'Apple takes three weeks' } });
  server.use(http.patch('*/api/v1/memory/:id', () => HttpResponse.error()));
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await asks.findByText('It was not saved. Check your connection, then try again.');
  expect(words.value).toBe('Apple takes three weeks');
  server.use(http.get('*/api/v1/memory', () => HttpResponse.error()));
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await asks.findByText('It may not be saved. Check your connection, then try again.');
});

test('R7-Memory-Delete: it asks first, and can be undone', async () => {
  await open();
  await pick(WEEKS, 'Delete');
  let asks = dialog('Delete this memory?');
  expect(screen.getByRole('dialog').textContent).toContain(
    `"${WEEKS}." Agents stop using it at once. This cannot be undone after 7 days.`,
  );
  fireEvent.click(asks.getByRole('button', { name: 'Keep it' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(state.asked).toEqual([]);

  await pick(WEEKS, 'Delete');
  asks = dialog('Delete this memory?');
  fireEvent.click(asks.getByRole('button', { name: 'Delete the memory' }));
  await screen.findByText('Deleted. Agents no longer use it.');
  expect(texts()).not.toContain(WEEKS);
  await pass(600);
  press('Undo');
  await vi.waitFor(() => {
    expect(texts()).toContain(WEEKS);
  });
  expect(state.asked.map(({ path }) => path)).toEqual(['delete weeks', 'restore weeks']);
});

test('R-08: what was deleted stands there for seven days, with its end', async () => {
  await open();
  await pick(WEEKS, 'Delete');
  fireEvent.click(dialog('Delete this memory?').getByRole('button', { name: 'Delete the memory' }));
  await screen.findByRole('heading', { level: 2, name: 'Deleted' });
  screen.getByText('Each of them can come back for 7 days.');
  screen.getByText('Until 1 January 2027, 10:15');
  // The toast is gone by then.
  await pass(11_000);
  press(`Bring it back: ${WEEKS}`);
  await vi.waitFor(() => {
    expect(texts()).toContain(WEEKS);
  });
  expect(screen.queryByRole('heading', { name: 'Deleted' })).toBeNull();
});

test('when the seven days are over, the page says so', async () => {
  await open({
    ...known,
    deleted: [{ id: 'old', text: 'Something old', undoUntil: '2026-12-25T10:16:00+02:00' }],
  });
  press('Bring it back: Something old');
  await screen.findByText('It did not come back');
  screen.getByText(/This can no longer be undone/);
});

test.each([
  ['delete', 'It was not deleted', 'It may not be deleted'],
  ['right', 'It was not settled', 'It may not be settled'],
])('a %s that did not arrive is not called done', async (what, not, maybe) => {
  await open(disagreeing);
  server.use(
    http.delete('*/api/v1/memory/:id', () => HttpResponse.error()),
    http.post('*/api/v1/memory/:id/right', () => HttpResponse.error()),
  );
  const send = async () => {
    if (what === 'right') {
      press(`This one is right: ${DAY}`);
      return;
    }
    fireEvent.click(
      row('Bookkeepers search').getByRole('button', {
        name: 'More for: Bookkeepers search, they do not scroll',
      }),
    );
    fireEvent.click(await screen.findByRole('menuitem', { name: 'Delete' }));
    await pass(600);
    fireEvent.click(
      dialog('Delete this memory?').getByRole('button', { name: 'Delete the memory' }),
    );
  };
  await send();
  await screen.findByText(not);
  await pass(600);
  server.use(http.get('*/api/v1/memory', () => HttpResponse.error()));
  await send();
  await screen.findByText(maybe);
  expect(screen.queryByText(/^(Deleted|Settled)\./)).toBeNull();
});

test('what arrived although its answer was lost is called done', async () => {
  await open();
  server.use(
    http.delete('*/api/v1/memory/:id', () => {
      state.memory = { ...known, all: known.all.filter(({ id }) => id !== 'weeks') };
      return HttpResponse.error();
    }),
  );
  await pick(WEEKS, 'Delete');
  fireEvent.click(dialog('Delete this memory?').getByRole('button', { name: 'Delete the memory' }));
  await screen.findByText('Deleted. Agents no longer use it.');
});

test('one that is gone in another window says so', async () => {
  await open();
  server.use(http.patch('*/api/v1/memory/:id', () => problem(404, 'not-found')));
  await pick(WEEKS, 'Correct');
  const asks = dialog('Correct this');
  fireEvent.change(asks.getByRole('textbox'), { target: { value: 'Other words' } });
  state.memory = { ...known, all: known.all.filter(({ id }) => id !== 'weeks') };
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await screen.findByText('This memory was deleted meanwhile');
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('while it opens it has its shape, and without the server it says so', async () => {
  server.use(http.get('*/api/v1/memory', () => delay('infinite'), { once: true }));
  const { follow } = renderAt('/memory');
  await screen.findByRole('heading', { level: 1, name: 'Memory' });
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  follow('/inbox');
  await screen.findByRole('heading', { level: 1, name: 'Inbox' });
});

test('without the server it says so, and comes after all', async () => {
  server.use(http.get('*/api/v1/memory', () => HttpResponse.error()));
  renderAt('/memory');
  await screen.findByText('Connection lost');
  state.memory = known;
  server.use(http.get('*/api/v1/memory', () => HttpResponse.json(state.memory)));
  press('Try again');
  await screen.findByText(WEEKS);
  expect(document.activeElement).toBe(screen.getByRole('main'));
});
