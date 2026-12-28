import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { Choice } from '../../api/inbox-contract';
import { answers, expired, inbox, now } from '../../testing/inbox';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const { server, state } = fakeServer();
beforeEach(() => {
  vi.useFakeTimers({ now, shouldAdvanceTime: true });
  state.inbox = structuredClone(inbox);
  server.use(
    http.post<{ id: string }, { choice: Choice }>(
      '*/api/v1/questions/:id/answer',
      async ({ params, request }) => {
        const { choice } = await request.json();
        state.asked.push({ path: `answer ${params.id}`, body: choice });
        const answered = answers[`${params.id} ${choice}`];
        if (!answered) return problem(404, 'not-found');
        state.inbox.open = state.inbox.open.filter(({ id }) => id !== params.id);
        state.inbox.answeredToday = [answered, ...state.inbox.answeredToday];
        return HttpResponse.json(answered);
      },
    ),
    http.post<{ id: string }>('*/api/v1/questions/:id/undo', ({ params }) => {
      state.asked.push({ path: `undo ${params.id}`, body: null });
      state.inbox.answeredToday = state.inbox.answeredToday.filter(({ id }) => id !== params.id);
      state.inbox.open = inbox.open.filter(
        ({ id }) => id === params.id || state.inbox.open.some((one) => one.id === id),
      );
      return HttpResponse.json(state.inbox);
    }),
  );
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
const today = () => {
  const side = screen.getByRole('heading', { name: 'Answered today' }).closest('.go-section');
  if (!(side instanceof HTMLElement)) throw new Error('no such part');
  return within(side);
};

async function open(address = '/inbox') {
  const page = renderAt(address);
  await screen.findByText('Ask buyers for €190 a month?');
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
    'Money, publishing, messages to real people and live trades wait for you, whatever an agent may do alone.',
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
  expect(today().getAllByRole('button', { name: 'Undo' })).toHaveLength(1);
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
  // Whoever pressed the button goes on at the way back.
  expect(document.activeElement?.textContent).toBe('Undo');
  expect(document.activeElement?.closest('.go-answered')).toBeTruthy();
  // It keeps its place when the server no longer lists it.
  await pass(31_000);
  expect(document.querySelectorAll('.go-section')[place]?.textContent).toContain(text);
  expect(screen.queryByText(short)?.closest('.go-toast') ?? null).toBeNull();
  const menu = screen.getByRole('navigation', { name: 'Main' });
  expect(within(menu).getByRole('button', { name: /^Inbox/ }).textContent).toContain('3');
});

test('an answer shows at once, before the server has said a word', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', async () => {
      await delay(3000);
      return HttpResponse.json(answers['ad-budget yes']);
    }),
  );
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
      'under "Answered today"': () => today().getAllByRole('button', { name: 'Undo' })[0],
    }[where];
    const undo = buttons?.();
    if (!(undo instanceof HTMLElement)) throw new Error('nothing to press');
    undo.focus();
    fireEvent.click(undo);
    await pass(200);
    expect(questions()).toEqual(inbox.open.map(({ question }) => question));
    expect(state.asked.at(-1)).toEqual({ path: 'undo ad-budget', body: null });
    expect(document.querySelector('.go-toast')).toBeNull();
    expect(document.activeElement).not.toBe(document.body);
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
  expect(today().queryByRole('button', { name: 'Undo' })).toBeNull();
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
  expect(document.activeElement?.textContent).toBe('Send again');
  await pass(61_000);
  // F21: nothing is sent later by itself.
  expect(state.asked).toHaveLength(1);
  server.use(
    http.post('*/api/v1/questions/:id/answer', async ({ request }) => {
      state.asked.push({ path: 'again', body: await request.json() });
      return HttpResponse.json(answers['ad-budget yes']);
    }),
  );
  press('Send again');
  await screen.findByText('Ad budget raised to €600. Clara starts at 11:00.');
  expect(state.asked.at(-1)).toEqual({ path: 'again', body: { choice: 'yes' } });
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
  expect(location()).toBe('/inbox/price-data');
});
