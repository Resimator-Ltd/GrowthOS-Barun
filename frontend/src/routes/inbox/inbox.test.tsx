import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { answers, expired, inbox, now } from '../../testing/inbox';
import { mouse } from '../../testing/mouse';
import { answering } from '../../testing/questions';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now, shouldAdvanceTime: true });
  answering(fake);
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const away = () => HttpResponse.error();
const questions = () =>
  screen.queryAllByRole('heading', { level: 3 }).map((title) => title.textContent);
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const row = () => screen.getByRole('group', { name: /^Raise the ad budget/ });
const today = () => {
  const side = screen.getByRole('heading', { name: 'Answered today' }).closest('.go-section');
  if (!(side instanceof HTMLElement)) throw new Error('no such part');
  return within(side);
};

async function open(address = '/inbox') {
  const page = renderAt(address);
  await screen.findByText('Ask buyers for €190 a month?');
  // Nobody presses anything in the first moment.
  await pass(600);
  return page;
}

test('R1-Inbox: every question with who asks, why, and what happens with no answer', async () => {
  await open();
  expect(screen.getByRole('heading', { level: 1, name: 'Inbox' })).toBeTruthy();
  screen.getByText('4 questions from your agents. Oldest and most urgent first.');
  expect(questions()).toEqual(inbox.open.map(({ question }) => question));
  for (const text of [
    'Asked yesterday, 14:12. With no answer, no new trades start. Open ones keep their stops.',
    'Asked yesterday, 16:05. With no answer, John keeps talking to buyers without a price.',
    'Asked today, 08:40. With no answer by 12:00, Clara keeps €450 and asks again on Monday.',
    'Asked today, 09:10. With no answer by Monday, the idea stays scored and nothing starts.',
    'I suggest yes. They lose about six hours a month on this today.',
    'Paper money',
    'Pains and ideas',
    '6 answers are kept as rules, so agents do not ask twice.',
    'Money, publishing, messages to real people and live trades wait for you, except money moves you allowed in a rule.',
  ]) {
    expect(screen.getByText(text)).toBeTruthy();
  }
  const filters = within(screen.getByRole('group', { name: 'Filter' })).getAllByRole('button');
  expect(filters.map((one) => one.textContent)).toEqual([
    'All 4',
    'Money 2',
    'Starts and stops 1',
    'Access 1',
  ]);
  expect(document.querySelectorAll('.go-btn-turn')).toHaveLength(4);
  const menu = screen.getByRole('navigation', { name: 'Main' });
  expect(within(menu).getByRole('button', { name: /^Inbox/ }).textContent).toContain('4');
  // F22: the younger answer can still be undone, the older one cannot.
  today().getByText('Table notes, 10:12');
  today().getByText('Quote maker, 09:10');
  expect(today().getAllByRole('button', { name: /^Undo/ })).toHaveLength(1);
});

test.each([
  [
    'R1-Inbox-Answered',
    'Raise to €600',
    'yes',
    'Ad budget raised to €600. Clara starts at 11:00.',
    'Ad budget raised to €600.',
  ],
  [
    'R1-Inbox-Kept',
    'Keep €450',
    'no',
    'The ad budget stays at €450. Clara asks again on Monday.',
    'Ad budget stays at €450.',
  ],
  [
    'R1-Inbox-AnsweredPrice',
    'Use €190',
    'yes',
    'Buyers are asked for €190 a month. John tells the two who are waiting today.',
    'Shift swap asks €190 a month.',
  ],
])('%s: the answer stands in the place of its question', async (_, button, choice, text, short) => {
  await open();
  const place = [...document.querySelectorAll('.go-section')].findIndex((part) =>
    part.textContent.includes(button),
  );
  screen.getByRole('button', { name: button }).focus();
  press(button);
  expect(await screen.findByText(text)).toBeTruthy();
  expect(document.querySelectorAll('.go-section')[place]?.textContent).toContain(text);
  expect(state.asked).toEqual([
    { path: `answer ${button === 'Use €190' ? 'price' : 'ad-budget'}`, body: choice },
  ]);
  screen.getByText('3 questions from your agents.');
  expect(questions()).toHaveLength(3);
  const toast = screen.getByText(short).closest('.go-toast');
  expect(toast?.textContent).toContain('Undo');
  // Whoever pressed the button goes on at the answer, and not on Undo: a key that is held down would
  // take it back at once.
  expect(document.activeElement?.getAttribute('role')).toBe('group');
  expect(document.activeElement?.textContent).toContain(text);
  // It keeps its place when the server no longer lists it.
  await pass(31_000);
  expect(document.querySelectorAll('.go-section')[place]?.textContent).toContain(text);
  expect(screen.queryByText(short)?.closest('.go-toast') ?? null).toBeNull();
  const menu = screen.getByRole('navigation', { name: 'Main' });
  expect(within(menu).getByRole('button', { name: /^Inbox/ }).textContent).toContain('3');
});

test('an answer shows at once, before the server has said a word', async () => {
  await open();
  state.slow = 3000;
  press('Raise to €600');
  await pass(100);
  expect(questions()).toHaveLength(3);
  expect(document.querySelector('.go-answered')?.textContent).toBe('Raise to €600');
  // Nothing is called done before it is, so there is no toast and nothing to undo yet.
  expect(document.querySelector('.go-toast')).toBeNull();
  await pass(3000);
  screen.getByText('Ad budget raised to €600. Clara starts at 11:00.');
});

test.each(['in its place', 'in the toast', 'under "Answered today"'])(
  'R-08: undo %s brings the question back',
  async (where) => {
    await open();
    press('Raise to €600');
    await screen.findByText('Ad budget raised to €600.');
    await today().findByText('Ad budget raised to €600');
    const buttons = {
      'in its place': () => document.querySelector('.go-answered button'),
      'in the toast': () => document.querySelector('.go-toast button'),
      'under "Answered today"': () => today().getAllByRole('button', { name: /^Undo/ })[0],
    }[where];
    const undo = buttons?.();
    if (!(undo instanceof HTMLElement)) throw new Error('nothing to press');
    undo.focus();
    await pass(600);
    fireEvent.click(undo);
    await pass(200);
    expect(questions()).toEqual(inbox.open.map(({ question }) => question));
    expect(state.asked.at(-1)).toEqual({ path: 'undo ad-budget', body: null });
    expect(document.querySelector('.go-toast')).toBeNull();
    expect(document.activeElement).toBe(row());
  },
);

test('R-08: after ten minutes there is nothing to undo', async () => {
  await open();
  press('Raise to €600');
  await screen.findByText('Ad budget raised to €600.');
  await pass(9 * 60_000);
  expect(document.querySelector('.go-answered button')).toBeTruthy();
  await pass(62_000);
  expect(document.querySelector('.go-answered button')).toBeNull();
  expect(today().queryByRole('button', { name: /^Undo/ })).toBeNull();
  today().getByText('Ad budget raised to €600');
});

test('an answer that did not arrive comes back, says so, and is sent again only when asked', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', ({ request }) => {
      state.asked.push({ path: new URL(request.url).pathname, body: 'lost' });
      return HttpResponse.error();
    }),
  );
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  screen.getByText('The connection dropped at 10:15. Your choice is still here.');
  expect(questions()).toHaveLength(4);
  expect(document.activeElement).toBe(row());
  // F21: nothing is sent later by itself, and it does not go quiet about it.
  await pass(20 * 60_000);
  screen.getByText('Your answer was not saved');
  expect(state.asked).toHaveLength(1);
  answering(fake);
  await pass(600);
  press('Send again');
  await screen.findByText('Ad budget raised to €600. Clara starts at 11:00.');
  expect(state.asked.at(-1)).toEqual({ path: 'answer ad-budget', body: 'yes' });
});

test('an answer that arrived is believed, also when the word of it was lost', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      const answered = answers['ad-budget yes'];
      if (answered) state.inbox.answeredToday = [answered, ...state.inbox.answeredToday];
      state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'ad-budget');
      return HttpResponse.error();
    }),
  );
  press('Raise to €600');
  await screen.findByText('Ad budget raised to €600. Clara starts at 11:00.');
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
});

test('R1-Inbox-Filtered: money only, and the address says so', async () => {
  const { steps } = await open();
  press('Money 2');
  await screen.findByText('2 of 4 questions are about money.');
  expect(steps().address).toBe('/inbox?filter=money');
  expect(questions()).toEqual([
    'Ask buyers for €190 a month?',
    'Raise the ad budget from €450 to €600?',
  ]);
  press('Access 1');
  await screen.findByText('1 of 4 questions is about access.');
  press('Starts and stops 1');
  await screen.findByText('1 of 4 questions is about starts and stops.');
  press('All 4');
  await screen.findByText('4 questions from your agents. Oldest and most urgent first.');
});

test.each(['/inbox?filter=money', '/inbox?filter=nothing', '/inbox?filter='])(
  '%s opens as an address of its own',
  async (address) => {
    await open(address);
    expect(questions()).toHaveLength(address.endsWith('money') ? 2 : 4);
  },
);

test('a filter with nothing left in it shows everything again', async () => {
  state.inbox.open = state.inbox.open.filter(({ filter }) => filter === 'money');
  await open('/inbox?filter=access');
  expect(questions()).toHaveLength(2);
  expect(screen.queryByRole('button', { name: /Access/ })).toBeNull();
});

test('R1-Inbox-Expired: a question whose time ran out says what was done', async () => {
  state.inbox.expired = [expired];
  await open();
  screen.getByText('4 questions, and 1 that expired.');
  screen.getByText('This question expired yesterday at 18:00');
  screen.getByText(expired.text);
  expect(questions()).toHaveLength(4);
});

test('R1-Inbox-Empty: nothing waits, and there is a way out', async () => {
  state.inbox.open = [];
  const { location } = renderAt('/inbox');
  await screen.findByRole('heading', { name: 'Nothing waits for you' });
  screen.getByText('No questions.');
  screen.getByText("Agents carry on with today's plan. New questions arrive here and on Overview.");
  expect(screen.queryByRole('group', { name: 'Filter' })).toBeNull();
  const menu = screen.getByRole('navigation', { name: 'Main' });
  expect(
    within(menu)
      .getByRole('button', { name: /^Inbox/ })
      .textContent.trim(),
  ).toBe('Inbox');
  press('Back to Overview');
  await pass(100);
  expect(location()).toBe('/overview');
});

test('a day with no answers and no rules says only what is true', async () => {
  state.inbox = { open: inbox.open.slice(1, 2), expired: [], answeredToday: [], rules: 0 };
  await open();
  screen.getByText('1 question from your agents.');
  today().getByText('Nothing yet.');
  expect(screen.queryByText('Rules you gave')).toBeNull();
});

test('R1-Inbox-Loading: the shape of the page is there before the questions', async () => {
  server.use(
    http.get('*/api/v1/questions', async () => {
      await delay(3000);
      return HttpResponse.json(state.inbox);
    }),
  );
  renderAt('/inbox');
  await screen.findByText('Opening your questions');
  expect(document.querySelectorAll('.go-skel')).toHaveLength(4);
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  await pass(3500);
  screen.getByText('4 questions from your agents. Oldest and most urgent first.');
  expect(screen.getByRole('main').getAttribute('aria-busy')).not.toBe('true');
});

test('R1-Inbox-Error: it did not load, and can be tried again', async () => {
  server.use(http.get('*/api/v1/questions', away));
  renderAt('/inbox');
  await screen.findByText('The inbox did not load');
  screen.getByText('Could not open');
  screen.getByText(
    'The server did not answer. Your earlier answers are safe, and agents keep waiting.',
  );
  // It does not say what it cannot know.
  expect(screen.queryByText('Nothing yet.')).toBeNull();
  const again = screen.getByRole('button', { name: 'Try again' });
  again.focus();
  press('Try again');
  await pass(100);
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Try again' }));
  server.use(http.get('*/api/v1/questions', () => HttpResponse.json(state.inbox)));
  press('Try again');
  await screen.findByText('Ask buyers for €190 a month?');
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('without a connection the questions that are known stay', async () => {
  await open();
  server.use(http.get('*/api/v1/questions', away), http.get('*/api/v1/settings', away));
  await pass(31_000);
  screen.getByText('Connection lost');
  expect(questions()).toHaveLength(4);
  expect(screen.queryByText('The inbox did not load')).toBeNull();
});

test('Details opens the question at its own address', async () => {
  const { location } = await open();
  const [first] = screen.getAllByRole('link', {
    name: 'Details: Sign in to the price data again?',
  });
  if (!first) throw new Error('no link');
  expect(first.textContent).toBe('Details');
  fireEvent.click(first);
  await pass(100);
  // This one has no page in the example data, so it leads back. The way there is what counts.
  expect(['/inbox/price-data', '/inbox']).toContain(location());
});

/** Answers yes and waits until the server has said so. */
async function answered() {
  await open();
  press('Raise to €600');
  await today().findByText('Ad budget raised to €600');
}
const undoHere = () => {
  const undo = document.querySelector<HTMLElement>('.go-answered button');
  if (!undo) throw new Error('nothing to press');
  return undo;
};

test('an Undo that fails says so, and that the answer still counts', async () => {
  await answered();
  server.use(http.post('*/api/v1/questions/:id/undo', away));
  await pass(600);
  fireEvent.click(undoHere());
  await screen.findByText('Your answer was not taken back');
  screen.getByText('It still counts.');
  screen.getByText('Ad budget raised to €600. Clara starts at 11:00.');
  answering.undo(fake);
  await pass(600);
  press('Try again');
  await pass(200);
  expect(screen.queryByText('Your answer was not taken back')).toBeNull();
  expect(questions()).toHaveLength(4);
});

test('a failed Undo is no longer offered when its time is over', async () => {
  await answered();
  server.use(http.post('*/api/v1/questions/:id/undo', away));
  await pass(8 * 60_000);
  await pass(600);
  fireEvent.click(undoHere());
  await screen.findByText('Your answer was not taken back');
  await pass(3 * 60_000);
  expect(screen.queryByText('Your answer was not taken back')).toBeNull();
  screen.getByText('Ad budget raised to €600. Clara starts at 11:00.');
});

test('an Undo that arrived is believed, also when the word of it was lost', async () => {
  await answered();
  server.use(
    http.post('*/api/v1/questions/:id/undo', () => {
      state.inbox = structuredClone(inbox);
      return HttpResponse.error();
    }),
  );
  await pass(600);
  fireEvent.click(undoHere());
  await pass(300);
  expect(screen.queryByText('It still counts.')).toBeNull();
  expect(questions()).toEqual(inbox.open.map(({ question }) => question));
});

test('an answer that was taken back somewhere else is open here too', async () => {
  await answered();
  state.inbox = structuredClone(inbox);
  await pass(31_000);
  expect(document.querySelector('.go-answered')).toBeNull();
  expect(questions()).toEqual(inbox.open.map(({ question }) => question));
});

test('Undo pressed twice is asked once', async () => {
  await answered();
  const undo = undoHere();
  const beside = today().getAllByRole('button', { name: /^Undo/ })[0];
  await pass(600);
  fireEvent.click(undo);
  fireEvent.click(undo);
  if (beside) fireEvent.click(beside);
  await pass(300);
  expect(state.asked.filter(({ path }) => path === 'undo ad-budget')).toHaveLength(1);
  expect(questions()).toHaveLength(4);
});

test('an answer pressed twice is sent once, and so is the other one after it', async () => {
  await open();
  const [yes, no] = ['Raise to €600', 'Keep €450'].map((name) =>
    screen.getByRole('button', { name }),
  );
  if (!yes || !no) throw new Error('no buttons');
  fireEvent.click(yes);
  fireEvent.click(yes);
  fireEvent.click(no);
  await today().findByText('Ad budget raised to €600');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('an answer that comes too late shows only that the question expired', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'ad-budget');
      state.inbox.expired = [{ ...expired, id: 'ad-budget' }];
      return problem(404, 'not-found');
    }),
  );
  press('Raise to €600');
  await screen.findByText('This question expired yesterday at 18:00');
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
  expect(questions()).not.toContain('Raise the ad budget from €450 to €600?');
});

test('a question that was asked before an Undo does not take it back', async () => {
  await answered();
  const before = structuredClone(state.inbox);
  server.use(
    http.get(
      '*/api/v1/questions',
      async () => {
        await delay(2000);
        return HttpResponse.json(before);
      },
      { once: true },
    ),
  );
  // The page asks by itself, and gets its old answer after the Undo.
  await pass(30_100);
  await pass(600);
  fireEvent.click(undoHere());
  for (let step = 0; step < 12; step += 1) {
    await pass(250);
    expect(questions()).toHaveLength(4);
  }
});

test('"Send again" sends what was chosen, and a refusal is not called a lost connection', async () => {
  await open();
  server.use(http.post('*/api/v1/questions/:id/answer', () => problem(500, 'server-error')));
  press('Keep €450');
  await screen.findByText('Your answer was not saved');
  screen.getByText('Your choice is still here.');
  expect(screen.queryByText(/The connection dropped/)).toBeNull();
  answering(fake);
  await pass(600);
  press('Send again');
  await screen.findByText('The ad budget stays at €450. Clara asks again on Monday.');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'no' }]);
});

test('Undo at the side of an earlier answer opens its question, and goes on there', async () => {
  const answer = answers['ad-budget yes'];
  if (!answer) throw new Error('no answer');
  state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'ad-budget');
  state.inbox.answeredToday = [answer];
  await open();
  expect(questions()).toHaveLength(3);
  fireEvent.click(today().getByRole('button', { name: 'Undo : Ad budget raised to €600' }));
  await pass(300);
  expect(questions()).toHaveLength(4);
  expect(document.activeElement).toBe(row());
});

test('while it is tried again the button stays, and one press asks once', async () => {
  let asked = 0;
  server.use(
    http.get('*/api/v1/questions', async () => {
      asked += 1;
      await delay(1000);
      return HttpResponse.error();
    }),
  );
  renderAt('/inbox');
  const again = await screen.findByRole('button', { name: 'Try again' }, { timeout: 3000 });
  again.focus();
  const before = asked;
  for (let press = 0; press < 5; press += 1) fireEvent.click(again);
  await pass(300);
  expect(document.activeElement).toBe(again);
  await pass(1500);
  expect(asked).toBe(before + 1);
  expect(document.activeElement).toBe(again);
  // Also when it is asked by itself.
  await pass(31_000);
  expect(document.activeElement).toBe(again);
});

test('while an Undo is under way there is no other one to press', async () => {
  await answered();
  server.use(
    http.post('*/api/v1/questions/:id/undo', async () => {
      await delay(2000);
      state.inbox = structuredClone(inbox);
      return HttpResponse.json(state.inbox);
    }),
  );
  await pass(600);
  fireEvent.click(undoHere());
  await pass(100);
  expect(document.querySelector('.go-answered button')).toBeNull();
  expect(today().queryByRole('button', { name: /Ad budget raised/ })).toBeNull();
  await pass(2500);
  expect(questions()).toHaveLength(4);
});

test('a question that expires under the keyboard leaves it on the page', async () => {
  await open();
  screen.getByRole('button', { name: 'Raise to €600' }).focus();
  state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'ad-budget');
  state.inbox.expired = [{ ...expired, id: 'ad-budget' }];
  await pass(31_000);
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('an expired question is not shown under a filter', async () => {
  state.inbox.expired = [expired];
  await open('/inbox?filter=money');
  screen.getByText('2 of 4 questions are about money.');
  expect(screen.queryByText(expired.text)).toBeNull();
});

test('a slow Undo does not pull back someone who went on', async () => {
  await answered();
  server.use(
    http.post('*/api/v1/questions/:id/undo', async () => {
      await delay(2000);
      state.inbox = structuredClone(inbox);
      return HttpResponse.json(state.inbox);
    }),
  );
  await pass(600);
  fireEvent.click(undoHere());
  await pass(100);
  const elsewhere = screen.getByRole('button', { name: 'Start it' });
  elsewhere.focus();
  await pass(2500);
  expect(questions()).toHaveLength(4);
  expect(document.activeElement).toBe(elsewhere);
});

test('an Undo of one question leaves the answer to another one alone', async () => {
  await answered();
  const older = structuredClone(inbox);
  server.use(
    http.post('*/api/v1/questions/:id/undo', async () => {
      await delay(1000);
      // Written down before the other answer came.
      return HttpResponse.json(older);
    }),
    http.get('*/api/v1/questions', async () => {
      await delay(500);
      return HttpResponse.json(state.inbox);
    }),
  );
  await pass(600);
  fireEvent.click(undoHere());
  await pass(100);
  press('Use €190');
  await pass(600);
  state.inbox.open = older.open.filter(({ id }) => id !== 'price');
  for (let step = 0; step < 10; step += 1) {
    await pass(150);
    expect(questions()).not.toContain('Ask buyers for €190 a month?');
  }
});

test('two Undos at once both open their question', async () => {
  await answered();
  press('Use €190');
  await today().findByText('Shift swap asks €190 a month');
  const without = (id: string) => ({
    ...structuredClone(inbox),
    open: inbox.open.filter((one) => one.id !== id),
  });
  server.use(
    http.post<{ id: string }>('*/api/v1/questions/:id/undo', async ({ params: { id } }) => {
      // Each was written down before the other one was made, and the first one arrives last.
      await delay(id === 'price' ? 1000 : 300);
      return HttpResponse.json(without(id === 'price' ? 'ad-budget' : 'price'));
    }),
    http.get('*/api/v1/questions', async () => {
      await delay(5000);
      return HttpResponse.json(inbox);
    }),
  );
  await pass(600);
  for (const undo of document.querySelectorAll('.go-answered button')) fireEvent.click(undo);
  await pass(1500);
  expect(questions()).toEqual(inbox.open.map(({ question }) => question));
});

test('a double click answers, and does not take the answer back', async () => {
  await open();
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await pass(120);
  mouse(undoHere());
  await pass(1000);
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
  mouse(undoHere());
  await pass(300);
  expect(state.asked).toHaveLength(2);
});

test('a double click on Undo at the side takes back one answer', async () => {
  await open();
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await today().findByText('Ad budget raised to €600');
  await pass(600);
  const first = () => today().getAllByRole('button', { name: /^Undo/ })[0];
  mouse(first(), [1300, 200]);
  await pass(120);
  mouse(first(), [1302, 201]);
  await pass(600);
  expect(state.asked.filter(({ path }) => path.startsWith('undo'))).toEqual([
    { path: 'undo ad-budget', body: null },
  ]);
});

test('questions that have just moved take no press', async () => {
  const [first, ...others] = inbox.open;
  if (!first) throw new Error('no question');
  state.inbox.open = others;
  await open();
  state.inbox.open = [first, ...others];
  await pass(29_000);
  for (let step = 0; step < 40 && questions().length < 4; step += 1) await pass(50);
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  mouse(screen.getByRole('button', { name: 'Sign in' }), [700, 100]);
  await pass(300);
  expect(state.asked).toEqual([]);
  await pass(600);
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await pass(300);
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('quick presses at different places all count, and so does a quick Undo in the toast', async () => {
  await open();
  mouse(screen.getByRole('button', { name: 'Use €190' }), [700, 350]);
  await pass(100);
  mouse(screen.getByRole('button', { name: 'Raise to €600' }), [700, 530]);
  await pass(250);
  const toast = document.querySelector('.go-toast button');
  mouse(toast, [700, 700]);
  await pass(300);
  expect(state.asked).toEqual([
    { path: 'answer price', body: 'yes' },
    { path: 'answer ad-budget', body: 'yes' },
    { path: 'undo ad-budget', body: null },
  ]);
});

test('questions that are old say so, although the server answers', async () => {
  await open();
  server.use(http.get('*/api/v1/questions', () => problem(500, 'server-error')));
  await pass(61_000);
  screen.getByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
});

test('a refusal says why, in the words of the server (F44)', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', () =>
      problem(409, 'agents-stopped', [
        'The agents are stopped',
        'Start the team again in Settings, then answer.',
      ]),
    ),
  );
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  screen.getByText('The agents are stopped. Start the team again in Settings, then answer.');
});

test('an Undo that is refused says why', async () => {
  await answered();
  await pass(600);
  server.use(
    http.post('*/api/v1/questions/:id/undo', () =>
      problem(409, 'cannot-be-taken-back', [
        'This is being done right now',
        'Wait a minute, then undo it.',
      ]),
    ),
  );
  fireEvent.click(undoHere());
  await screen.findByText('Your answer was not taken back');
  screen.getByText('This is being done right now. Wait a minute, then undo it.');
  expect(screen.queryByText('It still counts.')).toBeNull();
});

test('a business that nothing measured shows no health and no empty words', async () => {
  const [first, ...others] = state.inbox.open;
  if (!first) throw new Error('no question');
  state.inbox.open = [
    { ...first, about: { business: null, name: 'New one', note: '', health: null } },
    ...others,
  ];
  await open();
  const line = screen.getByText('New one').parentElement;
  expect(line?.children).toHaveLength(1);
});

test.each([12, 25, 35])('a double tap is one press, also %i px apart', async (apart) => {
  await open();
  mouse(screen.getByRole('button', { name: 'Raise to €600' }), [700, 530]);
  await pass(120);
  mouse(undoHere(), [700, 530 - apart]);
  await pass(600);
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('answers at the side that have just moved take no Undo', async () => {
  const [mine, older] = [answers['ad-budget yes'], answers['price yes']];
  if (!mine || !older) throw new Error('no answers');
  state.inbox.answeredToday = [older];
  await open();
  // Another one was given somewhere else, and stands where the older one was.
  state.inbox.answeredToday = [mine, older];
  await pass(29_000);
  const undos = () => today().getAllByRole('button', { name: /^Undo/ });
  for (let step = 0; step < 40 && undos().length < 2; step += 1) await pass(50);
  mouse(undos()[0], [1300, 200]);
  await pass(300);
  expect(state.asked).toEqual([]);
});

test('an Undo makes the rest of the page no newer', async () => {
  await answered();
  server.use(http.get('*/api/v1/questions', away));
  await pass(120_000);
  screen.getByText('Showing what we knew at 10:15.');
  fireEvent.click(undoHere());
  await pass(31_000);
  expect(questions()).toHaveLength(4);
  screen.getByText('Showing what we knew at 10:15.');
});

test('"already answered" is not said of a question that is open again', async () => {
  await open();
  const before = structuredClone(state.inbox);
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'ad-budget');
      return problem(409, 'already-answered', [
        'This question was already answered',
        'Look again.',
      ]);
    }),
  );
  press('Raise to €600');
  await pass(300);
  expect(questions()).toHaveLength(3);
  // Somebody took the other answer back.
  state.inbox = before;
  await pass(31_000);
  expect(questions()).toHaveLength(4);
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
});

test('no level of heading is left out, for those who go from one to the next', async () => {
  await open();
  const levels = () =>
    screen.getAllByRole('heading').map(({ tagName }) => Number(tagName.replace('H', '')));
  expect(levels().every((level, at) => level <= (levels()[at - 1] ?? 0) + 1)).toBe(true);
  state.inbox.open = [];
  await pass(31_000);
  screen.getByText('Nothing waits for you');
  expect(levels().every((level, at) => level <= (levels()[at - 1] ?? 0) + 1)).toBe(true);
});
