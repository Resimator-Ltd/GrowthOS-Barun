import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { MemoryPage } from '../../api/memory';
import { disagreeing, known, nothingKnown, remembering, rule } from '../../testing/memory';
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
  // Seen and heard.
  expect(screen.getAllByText('2 results for "app store".')).toHaveLength(2);
  expect(texts()).toEqual([DAY, WEEKS]);
  look(' CLARA ');
  expect(texts()).toEqual(['Bookkeepers search, they do not scroll']);
  // Seen and heard.
  expect(screen.getAllByText('1 result for "CLARA".')).toHaveLength(2);
  look('morning call');
  expect(texts()).toEqual([WEEKS]);
  // What is counted is what is shown, and it is heard.
  look('app store');
  press('Lessons 2');
  expect(screen.getByRole('status', { name: '' }).textContent).toBe('0 results for "app store".');
  // They are there, only not among the lessons.
  screen.getByText('2 results are of another kind.');
  expect(screen.queryByText('Nothing in memory matches "app store"')).toBeNull();
  expect(screen.queryByText('Nothing of this kind yet.')).toBeNull();
  press('All 6');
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
  expect(state.asked).toEqual([{ path: 'right day', body: 'weeks' }]);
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

test('three facts that disagree are asked about in pairs, and each press settles one', async () => {
  const three: MemoryPage = {
    ...known,
    conflicts: [
      ['weeks', 'day'],
      ['search', 'day'],
    ],
  };
  await open(three);
  const pairs = () => screen.queryAllByRole('heading', { name: 'Two facts disagree' }).length;
  expect(pairs()).toBe(2);
  const [first] = screen.getAllByRole('button', { name: `This one is right: ${DAY}` });
  if (!first) throw new Error('no button');
  fireEvent.click(first);
  await screen.findByText('The other one is deleted. Another fact still disagrees.');
  expect(pairs()).toBe(1);
  expect(texts()).toHaveLength(5);
  await pass(600);
  press('Both are right');
  await screen.findByText('Settled. Agents use both.');
});

test('both are right, and one of them still disagrees with a third', async () => {
  await open({
    ...known,
    conflicts: [
      ['weeks', 'day'],
      ['search', 'day'],
    ],
  });
  const [first] = screen.getAllByRole('button', { name: 'Both are right' });
  if (!first) throw new Error('no button');
  fireEvent.click(first);
  await screen.findByText('These two are settled. Another fact still disagrees.');
  expect(screen.queryByText('Settled. Agents use both.')).toBeNull();
});

test.each([[`This one is right: ${DAY}`], ['Both are right']])(
  'what another window settled meanwhile is not settled again: %s',
  async (button) => {
    await open(disagreeing);
    // There somebody said that the other one is right.
    state.memory = {
      ...known,
      all: known.all.filter(({ id }) => id !== 'day'),
      deleted: [{ id: 'day', text: DAY, undoUntil: '2027-01-01T10:15:00+02:00' }],
    };
    press(button);
    await screen.findByText('It was not settled');
    screen.getByText('This has changed meanwhile. Look at it again, then decide.');
    expect(screen.queryByText(/^Settled/)).toBeNull();
    expect(texts()).not.toContain(DAY);
  },
);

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

test('other words for one that still disagrees reach no agent, and it says so', async () => {
  await open(disagreeing);
  await pick(WEEKS, 'Correct');
  const asks = dialog('Correct this');
  fireEvent.change(asks.getByRole('textbox'), { target: { value: 'Apple takes three weeks' } });
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await screen.findByText('Saved. Agents use neither until you say which is right.');
});

test('the keyboard goes back to the menu of the row, whatever was decided', async () => {
  await open();
  const menu = () => row(WEEKS).getByRole('button', { name: `More for: ${WEEKS}` });
  for (const [item, button] of [
    ['Correct', 'Keep the old words'],
    ['Delete', 'Keep it'],
  ] as const) {
    await pick(WEEKS, item);
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: button }));
    expect(document.activeElement).toBe(menu());
  }
  await pick(WEEKS, 'Correct');
  const asks = dialog('Correct this');
  fireEvent.change(asks.getByRole('textbox'), { target: { value: `${WEEKS} or more` } });
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await screen.findByText('Saved. Agents use the new words.');
  expect(document.activeElement).toBe(
    row(WEEKS).getByRole('button', { name: `More for: ${WEEKS} or more` }),
  );
});

test('a correction has a length', async () => {
  await open();
  await pick(WEEKS, 'Correct');
  const asks = dialog('Correct this');
  fireEvent.change(asks.getByRole('textbox'), { target: { value: 'a'.repeat(2001) } });
  fireEvent.click(asks.getByRole('button', { name: 'Save the correction' }));
  await asks.findByText('Use at most 2,000 letters.');
  expect(state.asked).toEqual([]);
});

test('a question is quoted as it is', async () => {
  const [first, ...others] = known.all;
  if (!first) throw new Error('nothing known');
  await open({ ...known, all: [{ ...first, text: 'Why do they leave us?' }, ...others] });
  await pick('Why do they leave us?', 'Delete');
  expect(screen.getByRole('dialog').textContent).toContain('"Why do they leave us?" Agents stop');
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

test('when only deleted ones are left, it says that nothing is left', async () => {
  await open({
    ...nothingKnown,
    deleted: [{ id: 'old', text: 'Something old', undoUntil: '2027-01-01T10:15:00+02:00' }],
  });
  screen.getByText('Nothing is left.');
  screen.getByRole('button', { name: 'Bring it back: Something old' });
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

const withRule: MemoryPage = { ...known, all: [rule, ...known.all] };

test('F33: a rule stands under "About you", and can only be deleted', async () => {
  await open(withRule);
  expect(rows()[0]).toEqual([
    rule.text,
    'Your answer to Clara (Ads manager), 25 December.',
    'Only Clara',
  ]);
  screen.getByRole('button', { name: 'About you 2' });
  fireEvent.click(row(rule.text).getByRole('button', { name: `More for: ${rule.text}` }));
  const items = await screen.findAllByRole('menuitem');
  expect(items.map((item) => item.textContent.trim())).toEqual(['Delete']);
});

test('F33: deleting a rule says what follows, and offers no Undo that would not bring it back', async () => {
  // Another rule still lets a part of it through, so nobody says that the owner is asked from now on.
  const smaller = { ...rule, id: 'smaller', text: 'Let Clara move up to €50 a month.' };
  await open({ ...withRule, all: [smaller, ...withRule.all] });
  await pick(rule.text, 'Delete');
  const asks = dialog('Take this rule back?');
  asks.getByText(`"${rule.text}"`);
  asks.getByText(/It ends at once\. It can come back for 7 days, but only as a note\./);
  fireEvent.click(asks.getByRole('button', { name: 'Keep the rule' }));
  expect(state.asked).toEqual([]);
  await pick(rule.text, 'Delete');
  fireEvent.click(
    dialog('Take this rule back?').getByRole('button', { name: 'Take the rule back' }),
  );
  await screen.findByText('The rule has ended.');
  expect(screen.queryByText(/asked again/)).toBeNull();
  expect(texts()).toContain(smaller.text);
  expect(state.asked).toEqual([{ path: 'delete rule', body: null }]);
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  expect(texts()).not.toContain(rule.text);
  // What comes back says itself that it allows nothing.
  await pass(600);
  press(`Bring it back: No longer a rule: ${rule.text}`);
  await waitFor(() => {
    expect(texts()).toContain(`No longer a rule: ${rule.text}`);
  });
  expect(texts()).not.toContain(rule.text);
});

test('F33: when nobody knows whether the rule ended, the page does not say that it did', async () => {
  await open(withRule);
  server.use(http.delete('*/api/v1/memory/:id', () => HttpResponse.error()));
  server.use(http.get('*/api/v1/memory', () => HttpResponse.error()));
  await pick(rule.text, 'Delete');
  press('Take the rule back');
  await screen.findByText('The rule may still count');
  expect(screen.queryByText(/The rule has ended/)).toBeNull();
});

test('what is gone later is not said to be there', async () => {
  await open(withRule);
  // The answer is lost, and the server is slow to do it.
  server.use(http.delete('*/api/v1/memory/:id', () => HttpResponse.error()));
  await pick(rule.text, 'Delete');
  press('Take the rule back');
  await screen.findByText('The rule still counts');
  state.memory = known;
  await pass(31_000);
  expect(texts()).not.toContain(rule.text);
  expect(screen.queryByText('The rule still counts')).toBeNull();
});

test('F33: a rule that certainly did not end still counts', async () => {
  await open(withRule);
  server.use(http.delete('*/api/v1/memory/:id', () => problem(500, 'server-error')));
  await pick(rule.text, 'Delete');
  press('Take the rule back');
  await screen.findByText('The rule still counts');
  expect(texts()).toContain(rule.text);
});
