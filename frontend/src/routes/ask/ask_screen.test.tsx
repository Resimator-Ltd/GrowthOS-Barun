import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { AskPage, Talk } from '../../api/asking';
import { agents, at1015, employing } from '../../testing/agents';
import { answering, page, talks } from '../../testing/asking';
import { FakeEvents } from '../../testing/events';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';
import { tasks } from '../../testing/tasks';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: at1015, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const field = () => screen.getByRole<HTMLInputElement>('textbox', { name: 'Your question' });
/** Types and presses Enter. */
const send = (text: string) => {
  fireEvent.change(field(), { target: { value: text } });
  const { form } = field();
  if (form === null) throw new Error('the field is in no form');
  fireEvent.submit(form);
};
const lines = () => within(screen.getByRole('main')).getAllByRole('listitem');
const parts = () =>
  screen.queryAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const choose = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name: 'Who answers' }));
  fireEvent.click(screen.getByRole('option', { name }));
};
const told = () => state.asked.map(({ body }) => body);
/** The page shows a question before the server has it. */
const toldAll = (questions: unknown[]) =>
  waitFor(() => {
    expect(told()).toEqual(questions);
  });

async function open(address: string, known: AskPage = page, talk?: Talk) {
  const now = answering(fake, known, talk);
  const at = renderAt(address);
  await screen.findByRole('heading', { level: 1, name: 'Ask' });
  await pass(600);
  return { ...at, now };
}

test('R3-Ask: who answers, what an answer shows, and what was asked lately', async () => {
  await open('/ask');
  screen.getByText('Victoria (Chief) answers, or passes it to whoever knows best.');
  screen.getByText('Ask anything about the company');
  screen.getByText(
    'The answer shows who looked it up, the steps they took and where the numbers come from.',
  );
  expect(field().placeholder).toBe('Ask the Chief');
  expect(field().maxLength).toBe(2000);
  expect(parts()).toEqual(['Asked lately']);
  const row = (name: RegExp) => screen.getByRole('button', { name });
  expect(row(/^What needs me/).querySelector('em')?.textContent).toBe('Today, 08:50');
  expect(row(/^Why is Table/).querySelector('em')?.textContent).toBe('Yesterday');
  fireEvent.click(screen.getByRole('button', { name: 'Who answers' }));
  expect(screen.getAllByRole('option').map((one) => one.textContent)).toEqual([
    'Whoever knows best',
    'Victoria (Chief)',
    'Maya (Manager), Invoice check',
  ]);
  // One blue button (R-35).
  expect(document.querySelectorAll('main .go-btn-brand')).toHaveLength(1);
  // Calling waits for phase 8.
  expect(screen.queryByText('Or talk')).toBeNull();
});

test('a question goes to whoever knows best, and the page shows that somebody looks', async () => {
  const { steps } = await open('/ask');
  field().focus();
  send('  Which ads work best?  ');
  await screen.findByText('Looking it up');
  await toldAll([{ text: 'Which ads work best?', to: null, after: null }]);
  await waitFor(() => {
    expect(steps()).toEqual({ address: '/ask?to=best&talk=new', behind: true });
  });
  expect(lines()[0]?.textContent).toBe('Which ads work best?');
  expect(field().value).toBe('');
  expect(document.activeElement).toBe(field());
});

test('R3-Ask-Looking: each step comes in by itself, and then the answer', async () => {
  const { now } = await open('/ask?talk=ads', page, talks.looking);
  expect(lines().map((one) => one.className)).toEqual(['go-you', 'go-step', 'go-step']);
  within(lines()[1] ?? document.body).getByText('Victoria');
  within(lines()[2] ?? document.body).getByText('Looking through the records of Growth OS');
  expect(screen.queryByText('Looking it up')).toBeNull();
  expect(screen.getByRole('main').querySelector('ol')?.getAttribute('aria-live')).toBe('polite');
  now.talk = talks.answered;
  FakeEvents.live[0]?.says('talk.line');
  await screen.findByText(/^Search ads brought 4 paying customers/);
});

test('R3-Ask-Answer: r16 who found it, how, and where each number is from', async () => {
  await open('/ask?talk=ads', page, talks.answered);
  expect(lines()).toHaveLength(4);
  // Nobody looks any more.
  expect(document.querySelector('main .go-step')).toBeNull();
  within(lines()[3] ?? document.body).getByText('10:17');
  expect(parts()).toEqual(['Where this comes from', 'Asked lately']);
  screen.getByText('Google Ads, December');
  screen.getByText('Updated 09:40');
  screen.getByText('Stripe, new customers in December');
  screen.getByText('Updated yesterday, 10:02');
  const link = screen.getByRole<HTMLAnchorElement>('link', { name: 'Open in ads.example' });
  expect(link.href).toBe('https://ads.example/december');
  expect(screen.getAllByRole('link', { name: /^Open in/ })).toHaveLength(1);
});

test.each(['javascript:alert(1)', 'http://ads.example', 'nothing'])(
  'an address of a source that is no safe one is no link: %s',
  async (url) => {
    const [ads] = talks.answered.sources;
    if (ads === undefined) throw new Error('no source');
    await open('/ask?talk=ads', page, { ...talks.answered, sources: [{ ...ads, url }] });
    screen.getByText('Google Ads, December');
    expect(screen.queryByRole('link', { name: /^Open in/ })).toBeNull();
  },
);

test('R3-Ask-Unknown: whoever does not know says so and how to find out', async () => {
  await open('/ask?talk=ads', page, talks.unknown);
  screen.getByText(/^Nobody here knows/);
  screen.getByText(/^Sofia could ask the next ten customers/);
  screen.getByText('This is a guess-free answer');
  screen.getByText('When agents do not know, they say so. They do not fill the gap.');
  expect(screen.queryByText('What would you do?')).toBeNull();
});

test('why there is no answer stands there once, and it can be asked again', async () => {
  await open('/ask?talk=ads', page, talks.failed);
  const banner = within(screen.getByRole('alert'));
  banner.getByText('There is no answer');
  banner.getByText('No AI model is set for this work.');
  expect(lines()).toHaveLength(1);
  press('Try again');
  await screen.findByText('Looking it up');
  const text = 'Which ads brought paying customers to Invoice check this month?';
  await toldAll([{ text, to: 'maya', after: 'ads' }]);
});

test('asking more goes on in the same talk, with the same agent', async () => {
  await open('/ask?talk=ads', page, { ...talks.answered, to: 'maya' });
  screen.getByText('Maya (Manager) answers.');
  expect(field().placeholder).toBe('Ask Maya');
  press('What would you do?');
  await screen.findByText('Looking it up');
  await toldAll([{ text: 'What would you do?', to: 'maya', after: 'ads' }]);
  expect(lines()).toHaveLength(5);
  // Only the new question waits.
  expect(document.querySelector('main .go-step')).toBeNull();
});

test('one agent can be chosen, and the choice stays', async () => {
  const { steps } = await open('/ask');
  choose('Maya (Manager), Invoice check');
  await screen.findByText('Maya (Manager) answers.');
  expect(steps().address).toBe('/ask?to=maya');
  send('Is the fix ready?');
  await waitFor(() => {
    expect(steps().address).toBe('/ask?to=maya&talk=new');
  });
  choose('Whoever knows best');
  await screen.findByText(/^Victoria \(Chief\) answers, or passes it/);
  send('And now?');
  await waitFor(() => {
    expect(told()).toHaveLength(2);
  });
  await toldAll([
    { text: 'Is the fix ready?', to: 'maya', after: null },
    { text: 'And now?', to: null, after: 'new' },
  ]);
  choose('Victoria (Chief)');
  await screen.findByText('Victoria (Chief) answers.');
  expect(field().placeholder).toBe('Ask the Chief');
});

test('an earlier question opens, and the way back leads to a new one', async () => {
  const { steps } = await open('/ask', page, { ...talks.answered, id: 'today' });
  fireEvent.click(screen.getByRole('button', { name: /^What needs me/ }));
  await screen.findByText(/^Search ads brought 4 paying customers/);
  expect(steps().address).toBe('/ask?talk=today');
  fireEvent.click(
    within(screen.getByRole('main')).getAllByRole('button', { name: 'Ask' })[0] ?? document.body,
  );
  await screen.findByText('Ask anything about the company');
  expect(steps().address).toBe('/ask');
});

test('an old link to a talk or an agent leads to an empty page', async () => {
  const { steps } = await open('/ask?talk=gone&to=gone');
  await screen.findByText('Ask anything about the company');
  await waitFor(() => {
    expect(steps().address).toBe('/ask');
  });
});

test('without a Chief the owner chooses an agent', async () => {
  await open('/ask', { ...page, chief: null });
  screen.getByText('Maya (Manager) answers.');
  send('Is the fix ready?');
  await screen.findByText('Looking it up');
  await toldAll([{ text: 'Is the fix ready?', to: 'maya', after: null }]);
});

test('with nobody to ask there is no field', async () => {
  await open('/ask', { chief: null, others: [], lately: [] });
  screen.getByText('Nobody is there to ask.');
  expect(screen.queryByRole('textbox')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Who answers' })).toBeNull();
  expect(parts()).toEqual([]);
});

test('a question that did not arrive is not lost', async () => {
  await open('/ask');
  server.use(http.post('*/api/v1/ask', () => problem(500, 'server-error'), { once: true }));
  send('Which ads work best?');
  await screen.findByText('Your question was not sent');
  screen.getByText('Which ads work best?');
  screen.getByText('Try again in a few minutes.');
  server.use(http.post('*/api/v1/ask', () => HttpResponse.error(), { once: true }));
  press('Try again');
  await screen.findByText('Your question may not be sent');
  press('Try again');
  await screen.findByText('Looking it up');
  expect(screen.queryByText('Your question may not be sent')).toBeNull();
  await toldAll([{ text: 'Which ads work best?', to: null, after: null }]);
});

/** The server takes the question and answers only when it is told to. */
function slowly() {
  const going = new EventTarget();
  const waits = new Promise((resolve) => {
    going.addEventListener('go', resolve);
  });
  server.use(
    http.post('*/api/v1/ask', async ({ request }) => {
      state.asked.push({ path: 'ask', body: await request.clone().json() });
      await waits;
      return HttpResponse.json({ ...talks.looking, id: 'slow' });
    }),
  );
  return () => {
    going.dispatchEvent(new Event('go'));
  };
}

test('a question that is on its way stands there, and is not sent twice', async () => {
  await open('/ask?talk=ads', page, talks.failed);
  const goOn = slowly();
  press('Try again');
  await screen.findByText('Looking it up');
  expect(lines().at(-1)?.textContent).toBe(
    'Which ads brought paying customers to Invoice check this month?',
  );
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
  expect(field().readOnly).toBe(true);
  send('And another one?');
  await waitFor(() => {
    expect(told()).toHaveLength(1);
  });
  goOn();
  await screen.findByText('Looking through the records of Growth OS');
  expect(told()).toHaveLength(1);
  expect(field().readOnly).toBe(false);
});

test('whoever went somewhere else is not pulled back', async () => {
  const { steps } = await open('/ask', page, { ...talks.answered, id: 'today' });
  const goOn = slowly();
  send('Which ads work best?');
  await screen.findByText('Looking it up');
  fireEvent.click(screen.getByRole('button', { name: /^What needs me/ }));
  await screen.findByText(/^Search ads brought 4 paying customers/);
  // It is on its way in another talk.
  expect(screen.queryByText('Looking it up')).toBeNull();
  goOn();
  await waitFor(() => {
    expect(field().readOnly).toBe(false);
  });
  await pass(100);
  expect(steps().address).toBe('/ask?talk=today');
});

test('a question that did not arrive goes to its own talk, wherever the owner is by then', async () => {
  await open('/ask', page, { ...talks.answered, id: 'today' });
  server.use(
    http.post(
      '*/api/v1/ask',
      async () => {
        await delay(300);
        return problem(500, 'server-error');
      },
      { once: true },
    ),
  );
  send('Which ads work best?');
  fireEvent.click(screen.getByRole('button', { name: /^What needs me/ }));
  await screen.findByText(/^Search ads brought 4 paying customers/);
  await screen.findByText('Your question was not sent');
  press('Try again');
  await toldAll([{ text: 'Which ads work best?', to: null, after: null }]);
});

test('the field of a talk that opens meanwhile waits too, and takes no more letters', async () => {
  await open('/ask', page, { ...talks.answered, id: 'today' });
  const goOn = slowly();
  send('Which ads work best?');
  await screen.findByText('Looking it up');
  const first = field();
  fireEvent.click(screen.getByRole('button', { name: /^What needs me/ }));
  await screen.findByText(/^Search ads brought 4 paying customers/);
  expect(field()).not.toBe(first);
  expect(field().readOnly).toBe(true);
  expect(field().maxLength).toBe(2000);
  goOn();
  await waitFor(() => {
    expect(field().readOnly).toBe(false);
  });
});

test('why there was no answer is not something that was said', async () => {
  await open('/ask?talk=ads', page, talks.failed);
  const goOn = slowly();
  press('Try again');
  await screen.findByText('Looking it up');
  expect(lines().map((one) => one.className)).toEqual(['go-you', 'go-you']);
  goOn();
});

test('a question that did not arrive goes to whoever was asked', async () => {
  await open('/ask?to=maya', page, { ...talks.answered, id: 'today' });
  server.use(
    http.post(
      '*/api/v1/ask',
      async () => {
        await delay(300);
        return problem(500, 'server-error');
      },
      { once: true },
    ),
  );
  send('Is the fix ready?');
  fireEvent.click(screen.getByRole('button', { name: /^What needs me/ }));
  await screen.findByText(/^Search ads brought 4 paying customers/);
  await screen.findByText('Your question was not sent');
  press('Try again');
  await toldAll([{ text: 'Is the fix ready?', to: 'maya', after: null }]);
});

test('whoever left the page is not pulled back', async () => {
  const { steps } = await open('/ask');
  const goOn = slowly();
  send('Which ads work best?');
  await screen.findByText('Looking it up');
  fireEvent.click(screen.getByRole('button', { name: /^Inbox/ }));
  await waitFor(() => {
    expect(steps().address).toBe('/inbox');
  });
  goOn();
  await pass(500);
  expect(steps().address).toBe('/inbox');
});

test('when the page does not come it says so, and tries again', async () => {
  server.use(http.get('*/api/v1/ask', () => HttpResponse.error()));
  renderAt('/ask');
  await screen.findByText('Connection lost');
  answering(fake, page);
  press('Try again');
  await screen.findByText('Ask anything about the company');
});

test.each(['ask', 'ask/ads'])('old news says that it is old: %s', async (part) => {
  await open('/ask?talk=ads', page, talks.answered);
  server.use(http.get(`*/api/v1/${part}`, () => problem(500, 'server-error')));
  await pass(61_000);
  screen.getByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
});

test('in a longer talk the last question is asked again', async () => {
  const { lines, ...failed } = talks.failed;
  const [first, why] = lines;
  if (!first || !why) throw new Error('the talk has two lines');
  const last = { ...first, text: 'And last month?' };
  await open('/ask?talk=ads', page, { ...failed, lines: [first, why, last, why] });
  press('Try again');
  await toldAll([{ text: 'And last month?', to: 'maya', after: 'ads' }]);
});

test('the page of an agent leads to asking that agent', async () => {
  employing(fake, { ...agents.working, id: 'maya', name: 'Maya', role: 'Manager' });
  answering(fake, page);
  const { steps } = renderAt('/agent/maya');
  await screen.findByRole('heading', { level: 1, name: 'Maya (Manager)' });
  await pass(600);
  press('Ask');
  await screen.findByText('Maya (Manager) answers.');
  expect(steps().address).toBe('/ask?to=maya');
});

test('a task leads to asking whoever does it', async () => {
  answering(fake, page);
  state.task = tasks.running;
  renderAt(`/task/${tasks.running.id}`);
  fireEvent.click(await screen.findByRole('button', { name: 'Ask Erik' }));
  await screen.findByText('Ask anything about the company');
});

test('the first day leads to asking the Chief', async () => {
  answering(fake, page);
  const { steps } = renderAt('/overview');
  const button = await screen.findByRole('button', { name: 'Ask Victoria' });
  // Quiet, because the page has its one blue button already (F7).
  expect(button.className).not.toContain('go-btn-brand');
  await pass(600);
  fireEvent.click(button);
  await screen.findByText('Ask anything about the company');
  expect(steps().address).toBe('/ask');
});
