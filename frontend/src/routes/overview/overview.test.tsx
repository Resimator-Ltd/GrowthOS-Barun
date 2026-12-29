import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { FakeEvents } from '../../testing/events';
import { answers, expired, now } from '../../testing/inbox';
import { city } from '../../testing/map';
import { mouse } from '../../testing/mouse';
import { answering } from '../../testing/questions';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const away = () => HttpResponse.error();
const press = (name: string | RegExp) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const parts = () =>
  screen.queryAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const page = () => within(screen.getByRole('main'));

async function open() {
  const opened = renderAt('/overview');
  await screen.findByRole('heading', { level: 1, name: 'Overview' });
  await pass(300);
  // Nobody presses anything in the first moment.
  await pass(600);
  return opened;
}

test('R1-Overview-FirstDay: what is good to do first, and what will be here', async () => {
  await open();
  screen.getByText('Your first day');
  expect(parts()).toEqual(['Good to do first', 'What you will see here', 'Today', 'Your Chief']);
  screen.getByRole('heading', { name: 'Your city is empty' });
  screen.getByText(
    'The first building goes up when you start an idea. The idea factory can begin today.',
  );
  screen.getByText('Three steps, about ten minutes. You can skip any of them.');
  screen.getByRole('heading', { name: 'Nothing planned' });
  const strip = document.querySelector('.go-strip')?.textContent;
  for (const text of [
    'Money in€0Fills in with your first customer',
    'Agents working1Victoria (Chief) is here',
    'Businesses0Start one from an idea',
    'Waiting for you0Questions arrive here',
  ]) {
    expect(strip).toContain(text);
  }
  screen.getByText('Ready to plan your first day');
  // F16: asking needs a model, which comes in phase 2.
  expect(screen.queryByText('Ask Victoria')).toBeNull();
});

test('F7 and R-35: one blue button, and nothing pink while nothing waits', async () => {
  await open();
  const blue = [...document.querySelectorAll('.go-btn-brand')].map((one) => one.textContent);
  expect(blue).toEqual(['Look for ideas']);
  expect(document.querySelectorAll('.go-btn-turn')).toHaveLength(0);
});

test.each([
  ['Look for ideas', '/ideas'],
  ['Open the calendar', '/calendar'],
  [/^Connect your calendar/, '/calendar'],
  [/^Set the AI budget/, '/finances'],
  [/^Tell the idea factory where to look/, '/ideas'],
])('%s leads to %s', async (button, address) => {
  const { location } = await open();
  press(button);
  await pass(100);
  expect(location()).toBe(address);
});

test('what waits comes first, with the first question to answer here', async () => {
  answering(fake);
  const { location } = await open();
  screen.getByText('Friday 25 December, 10:15');
  expect(parts()[0]).toBe('Waiting for you');
  screen.getByText('4 decisions, the oldest since yesterday');
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  expect(document.querySelectorAll('.go-btn-turn')).toHaveLength(1);
  expect(document.querySelector('.go-strip')?.textContent).toContain('Waiting for you4');
  const menu = screen.getByRole('navigation', { name: 'Main' });
  expect(within(menu).getByRole('button', { name: /^Inbox/ }).textContent).toContain('4');
  press('Open inbox');
  await pass(100);
  expect(location()).toBe('/inbox');
});

test('R1-Overview-After: an answer makes it one fewer, and can be undone', async () => {
  answering(fake);
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget' || id === 'price');
  await open();
  screen.getByText('2 decisions, the oldest since yesterday');
  press('Use €190');
  await screen.findByText('Shift swap asks €190 a month.');
  screen.getByText('1 decision, since 08:40');
  screen.getByRole('heading', { level: 3, name: 'Raise the ad budget from €450 to €600?' });
  // Not on the next pink button: a key that is held down would answer that one too.
  expect(document.activeElement?.getAttribute('role')).toBe('group');
  await pass(600);
  press('Undo');
  await screen.findByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
  expect(state.asked).toEqual([
    { path: 'answer price', body: 'yes' },
    { path: 'undo price', body: null },
  ]);
});

test('R1-Overview-Clear: nothing waits any more', async () => {
  answering(fake);
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget');
  state.inbox.answeredToday = [];
  const { location } = await open();
  press('Keep €450');
  await screen.findByText('Nothing waits for you. You answered 1 question today.');
  press('See your answers');
  await pass(100);
  expect(location()).toBe('/inbox');
});

test('an answer that did not arrive says so here too', async () => {
  answering(fake);
  await open();
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press('Pause trading');
  await screen.findByText('Your answer was not saved');
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  await pass(600);
  press('Send again');
  await pass(200);
  expect(state.asked).toEqual([{ path: 'answer price-data', body: 'no' }]);
});

test('with a business nothing says that the city is empty', async () => {
  answering(fake);
  state.facts = { businesses: 3, agentsWorking: 7, chief: null };
  await open();
  expect(parts()).toEqual(['Waiting for you', 'Key numbers', 'For you to do', 'Happening now']);
  expect(screen.queryByText('Your city is empty')).toBeNull();
  expect(screen.queryByText('Nothing planned')).toBeNull();
});

test('R1-Overview-Loading: the shape is there before the answers', async () => {
  const slow = async () => {
    await delay(3000);
    return HttpResponse.json(state.facts);
  };
  server.use(http.get('*/api/v1/overview', slow));
  renderAt('/overview');
  await screen.findByText('Opening your city');
  screen.getByText('Friday 25 December');
  expect(screen.getByRole('main').getAttribute('aria-busy')).toBe('true');
  expect(document.querySelectorAll('.go-skel').length).toBeGreaterThan(1);
  await pass(3500);
  screen.getByText('Your city is empty');
});

test('R1-Overview-Offline: what was known stays, with its time', async () => {
  answering(fake);
  await open();
  server.use(
    http.get('*/api/v1/questions', away),
    http.get('*/api/v1/overview', away),
    http.get('*/api/v1/settings', away),
  );
  await pass(31_000);
  screen.getByText('Connection lost');
  // F21: no promise that an answer is sent later.
  screen.getByText('Showing what we knew at 10:15.');
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
});

test('a server that cannot say what is here can be tried again', async () => {
  server.use(http.get('*/api/v1/overview', () => problem(500, 'server-error')));
  await open();
  await screen.findByText('Connection lost');
  expect(page().queryByText('Your city is empty')).toBeNull();
  server.use(http.get('*/api/v1/overview', () => HttpResponse.json(state.facts)));
  press('Try again');
  await screen.findByText('Your city is empty');
});

test('R-05: an answer with a rule is sent again only where its box can be seen', async () => {
  answering(fake);
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget');
  const { location } = renderAt('/inbox/ad-budget');
  fireEvent.click(await screen.findByRole('checkbox', { name: /^Always do this/ }));
  await pass(600);
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  const menu = screen.getByRole('navigation', { name: 'Main' });
  fireEvent.click(within(menu).getByRole('button', { name: 'Overview' }));
  await screen.findByText('1 decision, since 08:40');
  screen.getByText('Your answer was not saved');
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
  press('Details');
  await screen.findByText('What you are deciding');
  expect(location()).toBe('/inbox/ad-budget');
  expect(state.asked).toEqual([]);
});

test('a first business is noticed without a new visit', async () => {
  await open();
  screen.getByText('Your city is empty');
  state.facts = { ...state.facts, businesses: 1 };
  await pass(31_000);
  expect(screen.queryByText('Your city is empty')).toBeNull();
});

test('a double click answers one question, and not the one that comes after it', async () => {
  answering(fake);
  await open();
  const place = () => document.querySelector('.go-acts .go-btn:last-child');
  mouse(place());
  await pass(120);
  screen.getByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
  mouse(place());
  await pass(200);
  mouse(place());
  await pass(1000);
  expect(state.asked).toEqual([{ path: 'answer price-data', body: 'no' }]);
  // Later it is a press of its own.
  mouse(screen.getByRole('button', { name: 'Use €190' }));
  await pass(300);
  expect(state.asked).toHaveLength(2);
});

test('a question that has just come takes no press', async () => {
  answering(fake);
  await open();
  state.inbox.open = state.inbox.open.slice(1);
  await pass(29_000);
  for (let step = 0; step < 40; step += 1) {
    await pass(50);
    const button = screen.queryByRole('button', { name: 'Use €190' });
    if (!button) continue;
    mouse(button);
    break;
  }
  await pass(300);
  expect(state.asked).toEqual([]);
  await pass(600);
  mouse(screen.getByRole('button', { name: 'Use €190' }));
  await pass(300);
  expect(state.asked).toEqual([{ path: 'answer price', body: 'yes' }]);
});

test('a quick Undo in the toast counts', async () => {
  answering(fake);
  await open();
  mouse(screen.getByRole('button', { name: 'Pause trading' }));
  await pass(350);
  mouse(screen.getByRole('button', { name: 'Undo' }), [600, 850]);
  await pass(300);
  expect(state.asked.at(-1)).toEqual({ path: 'undo price-data', body: null });
});

test('while a lost answer is sent again its question stays where it is', async () => {
  answering(fake);
  const [first, ...others] = state.inbox.open;
  if (!first) throw new Error('no question');
  state.inbox.open = others;
  await open();
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press('Use €190');
  await screen.findByText('Your answer was not saved');
  state.inbox.open = [first, ...others];
  await pass(31_000);
  state.slow = 1000;
  press('Send again');
  await pass(500);
  expect(document.querySelector('.go-answered')?.textContent).toBe('Use €190');
  expect(screen.queryByText('Sign in to the price data again?')).toBeNull();
  await pass(1500);
});

test('the oldest part of the page tells from when it is', async () => {
  answering(fake);
  await open();
  server.use(http.get('*/api/v1/questions', away));
  await pass(120_000);
  server.use(http.get('*/api/v1/overview', away));
  await pass(61_000);
  // The facts are from 10:17 or later, and the questions from 10:15.
  screen.getByText('Showing what we knew at 10:15.');
});

test('an answer makes the rest of the page no newer', async () => {
  answering(fake);
  await open();
  server.use(http.get('*/api/v1/questions', away));
  await pass(120_000);
  screen.getByText('Showing what we knew at 10:15.');
  press('Pause trading');
  await screen.findByText('Trading is paused.');
  await pass(31_000);
  screen.getByText('Showing what we knew at 10:15.');
});

test('a part that never came has no time', async () => {
  answering(fake);
  server.use(http.get('*/api/v1/overview', away));
  await open();
  screen.getByText('Connection lost');
  expect(screen.queryByText(/Showing what we knew/)).toBeNull();
  // Whether there is a plan is not known either.
  state.inbox.open = [];
  await pass(31_000);
  screen.getByText(/^Nothing waits for you\./);
  expect(screen.queryByText("Agents carry on with today's plan.")).toBeNull();
});

test('the oldest question is the one that waits longest, wherever it stands', async () => {
  answering(fake);
  state.inbox.open = [...state.inbox.open].reverse();
  await open();
  screen.getByText('4 decisions, the oldest since yesterday');
  state.inbox.open = state.inbox.open.filter(
    ({ id }) => id === 'ad-budget' || id === 'late-orders',
  );
  await pass(31_000);
  screen.getByText('2 decisions, the oldest since 08:40');
});

test('the keyboard does not slide from one question to the next', async () => {
  answering(fake);
  await open();
  screen.getByRole('button', { name: 'Sign in' }).focus();
  // It was answered on another page.
  state.inbox.open = state.inbox.open.slice(1);
  await pass(31_000);
  screen.getByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('an Undo that fails says so here too', async () => {
  answering(fake);
  await open();
  await pass(1000);
  press('Pause trading');
  await screen.findByText('Trading is paused.');
  await pass(1000);
  server.use(http.post('*/api/v1/questions/:id/undo', away, { once: true }));
  await pass(600);
  press('Undo');
  await screen.findByText('Your answer was not taken back');
  screen.getByText('It still counts.');
  await pass(1000);
  await pass(600);
  press('Try again');
  await screen.findByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  expect(screen.queryByText('Your answer was not taken back')).toBeNull();
});

test('an answer that did not arrive stays in sight when a new question comes', async () => {
  answering(fake);
  const [first, ...others] = state.inbox.open;
  if (!first) throw new Error('no question');
  state.inbox.open = others;
  await open();
  await pass(1000);
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press('Use €190');
  await screen.findByText('Your answer was not saved');
  state.inbox.open = [first, ...others];
  await pass(31_000);
  screen.getByText('Your answer was not saved');
  screen.getByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
});

test('with businesses and nothing to answer it says that nothing waits', async () => {
  state.facts = { businesses: 3, agentsWorking: 7, chief: null };
  await open();
  screen.getByText('Nothing waits for you.');
  screen.getByText("Agents carry on with today's plan.");
  screen.getByText('Friday 25 December, 10:15');
});

test('on a first day nobody is said to carry on with a plan', async () => {
  answering(fake);
  state.inbox.open = [];
  await open();
  screen.getByText('Nothing waits for you. You answered 2 questions today.');
  screen.getByText('Nothing planned');
  expect(screen.queryByText("Agents carry on with today's plan.")).toBeNull();
});

test('an answer from before midnight is not one of today', async () => {
  answering(fake);
  vi.setSystemTime(new Date('2026-12-26T00:03:00+02:00'));
  state.inbox.open = [];
  await open();
  screen.getByText('Nothing waits for you.');
  expect(screen.queryByText(/You answered/)).toBeNull();
});

test('after a question that expired it is no first day', async () => {
  state.inbox.expired = [expired];
  await open();
  expect(screen.queryByText('Your first day')).toBeNull();
  screen.getByText('Friday 25 December, 10:15');
});

test.each(['overview', 'questions'])('old news says that it is old: %s', async (part) => {
  answering(fake);
  await open();
  server.use(http.get(`*/api/v1/${part}`, () => problem(500, 'server-error')));
  await pass(61_000);
  screen.getByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
  server.use(
    http.get('*/api/v1/overview', () => HttpResponse.json(state.facts)),
    http.get('*/api/v1/questions', () => HttpResponse.json(state.inbox)),
  );
  press('Try again');
  await pass(300);
  expect(screen.queryByText('Connection lost')).toBeNull();
});

test('the questions are there although the rest is not', async () => {
  answering(fake);
  server.use(http.get('*/api/v1/overview', () => problem(500, 'server-error')));
  await open();
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  screen.getByText('Connection lost');
  expect(screen.queryByText('Your city is empty')).toBeNull();
});

test('while an answer is under way there is nothing else to press', async () => {
  answering(fake);
  state.slow = 2000;
  await open();
  await pass(1000);
  press('Pause trading');
  await pass(100);
  expect(document.querySelector('.go-answered')?.textContent).toBe('Pause trading');
  expect(document.querySelector('.go-btn-turn')).toBeNull();
  await pass(2500);
});

test('the agents are counted by the server', async () => {
  state.facts = { businesses: 0, agentsWorking: 4, chief: null };
  await open();
  expect(document.querySelector('.go-strip')?.textContent).toContain('Agents working4');
  expect(parts()).not.toContain('Your Chief');
});

test('after Undo the keyboard goes on at what waits', async () => {
  answering(fake);
  await open();
  press('Pause trading');
  await screen.findByText('Trading is paused.');
  await pass(600);
  const undo = screen.getByRole('button', { name: 'Undo' });
  undo.focus();
  fireEvent.click(undo);
  await screen.findByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'Waiting for you' }));
});

test('a refusal is not called a lost connection', async () => {
  answering(fake);
  await open();
  server.use(http.post('*/api/v1/questions/:id/answer', () => problem(500, 'server-error')));
  press('Pause trading');
  await screen.findByText('Your choice is still here.');
  expect(screen.queryByText(/The connection dropped/)).toBeNull();
});

test('when the page comes after all, the keyboard goes on in it', async () => {
  server.use(http.get('*/api/v1/questions', away));
  await open();
  const again = await screen.findByRole('button', { name: 'Try again' });
  again.focus();
  server.use(http.get('*/api/v1/questions', () => HttpResponse.json(state.inbox)));
  // By itself, and not by a press.
  await pass(31_000);
  screen.getByText('Your city is empty');
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

const refusal = (type: 'question-expired' | 'already-answered' | 'question-changed') =>
  http.post<{ id: string }>('*/api/v1/questions/:id/answer', ({ params: { id } }) => {
    if (type !== 'question-changed') {
      state.inbox.open = state.inbox.open.filter((one) => one.id !== id);
    }
    return problem(409, type, ['The time for this question ran out', 'Load the page again.']);
  });

test.each(['question-expired', 'already-answered'] as const)(
  'an answer that was refused is not lost behind the next question: %s',
  async (type) => {
    answering(fake);
    const { location } = await open();
    server.use(refusal(type));
    press('Pause trading');
    await screen.findByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
    screen.getByText('Your answer was not saved');
    screen.getByText('The time for this question ran out. Load the page again.');
    // It stays until the next answer, and leads to what became of the question.
    await pass(31_000);
    screen.getByText('Your answer was not saved');
    press('Details');
    await pass(100);
    expect(location()).toMatch(/^\/inbox/);
  },
);

test('the next answer takes the place of a refused one', async () => {
  answering(fake);
  await open();
  server.use(refusal('question-expired'));
  press('Pause trading');
  await screen.findByText('Your answer was not saved');
  answering(fake);
  state.inbox.open = state.inbox.open.slice(1);
  await pass(600);
  press('Use €190');
  await screen.findByText('Shift swap asks €190 a month.');
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
});

test('a refusal that is still open says why', async () => {
  answering(fake);
  await open();
  server.use(refusal('question-changed'));
  press('Pause trading');
  await screen.findByText('The time for this question ran out. Load the page again.');
  // Sending it again would be refused again.
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
});

test('a lost answer to a question that ran out meanwhile is told as well', async () => {
  answering(fake);
  await open();
  server.use(
    http.post<{ id: string }>('*/api/v1/questions/:id/answer', ({ params: { id } }) => {
      state.inbox.open = state.inbox.open.filter((one) => one.id !== id);
      return HttpResponse.error();
    }),
  );
  press('Pause trading');
  await screen.findByText('Your answer was not saved');
  screen.getByText('The connection dropped at 10:15.');
  // The question is gone, and the choice with it.
  expect(screen.queryByText(/Your choice is still here/)).toBeNull();
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
});

test('a lost answer that did arrive is not called lost', async () => {
  answering(fake);
  await open();
  server.use(
    http.post<{ id: string }>('*/api/v1/questions/:id/answer', ({ params: { id } }) => {
      const answered = answers['price-data no'];
      state.inbox.open = state.inbox.open.filter((one) => one.id !== id);
      if (answered) state.inbox.answeredToday = [answered];
      return HttpResponse.error();
    }),
  );
  press('Pause trading');
  await screen.findByRole('heading', { level: 3, name: 'Ask buyers for €190 a month?' });
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
});

/** A company that is at work, as in R1-Overview. */
function atWork() {
  answering(fake);
  state.facts = { ...state.facts, businesses: 6, agentsWorking: 46 };
  state.map = city;
}

test('R1-Overview: what waits, the key numbers, what else to do and what happens now', async () => {
  atWork();
  const { location } = await open();
  expect(parts()).toEqual(['Waiting for you', 'Key numbers', 'For you to do', 'Happening now']);
  const strip = document.querySelector('.go-strip')?.textContent;
  // Invoice check, Late payments and Quote maker are selling or growing.
  expect(strip).toContain('Agents working463 of them in live businesses');
  expect(strip).toContain('Businesses63 of them live');
  page().getByText('46 agents in 6 businesses');
  page().getByText('Check old phones, Job photos');
  // What has no source yet is not there, and no zero stands in for it (F28).
  for (const later of [/€\d/, /AI spend/, /Best/, /Keep or drop/, /R&D lab/, /Calendar/]) {
    expect(
      page()
        .queryAllByText(later)
        .filter((one) => !one.closest('.go-todo, .go-q')),
    ).toEqual([]);
  }
  fireEvent.click(page().getByRole('button', { name: 'Map' }));
  await pass(100);
  expect(location()).toBe('/map');
});

test('the other decisions stand under "For you to do", without the one that is asked', async () => {
  atWork();
  const { location } = await open();
  screen.getByRole('heading', { level: 3, name: 'Sign in to the price data again?' });
  const todo = () =>
    [...document.querySelectorAll('.go-todo .go-tbody')].map((item) => item.textContent);
  expect(todo()).toHaveLength(3);
  expect(todo()).toContain('Raise the ad budget from €450 to €600?Invoice check');
  expect(todo().join()).not.toContain('Sign in to the price data again?');
  // Nothing here can be ticked off: only the owner's answer does that.
  expect(screen.queryByRole('button', { name: /^Mark/ })).toBeNull();
  press(/^Raise the ad budget/);
  await pass(100);
  expect(location()).toBe('/inbox/ad-budget');
});

test('with one decision there is nothing else to do', async () => {
  atWork();
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'price');
  await open();
  expect(parts()).toEqual(['Waiting for you', 'Key numbers', 'Happening now']);
});

test('what agents do changes without a reload', async () => {
  atWork();
  await open();
  state.map = { ...city, working: 40, now: [] };
  FakeEvents.live[0]?.says('task.step');
  await screen.findByText('Nobody is at a task right now.');
  page().getByText('46 agents in 6 businesses, 6 stopped or paused');
  expect(document.querySelector('.go-strip')?.textContent).toContain('Agents working40');
});

test('it asks again by itself how many work', async () => {
  atWork();
  await open();
  state.map = { ...city, working: 12 };
  await pass(31_000);
  expect(document.querySelector('.go-strip')?.textContent).toContain('Agents working12');
});

test('without the map the rest is there, and the page says that something is missing', async () => {
  atWork();
  server.use(http.get('*/api/v1/map', away));
  await open();
  expect(parts()).toEqual(['Waiting for you', 'For you to do']);
  screen.getByText('Connection lost');
});

test('R-17: what is older than 15 minutes says from when it is, before any answer fails', async () => {
  atWork();
  await open();
  const never = () => new Promise<Response>(() => undefined);
  server.use(
    http.get('*/api/v1/questions', never),
    http.get('*/api/v1/overview', never),
    http.get('*/api/v1/map', never),
  );
  // The computer slept.
  vi.setSystemTime(new Date(now.getTime() + 14 * 60_000));
  await pass(31_000);
  expect(screen.queryByText(/Showing what we knew/)).toBeNull();
  vi.setSystemTime(new Date(now.getTime() + 16 * 60_000));
  // The page looks at the clock every five seconds, and no question has failed yet.
  await pass(5000);
  screen.getByText('Showing what we knew at 10:15.');
});
