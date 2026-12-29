import { act, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import { answers, now, whole } from '../../testing/inbox';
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
const press = (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
};
const parts = () =>
  screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const part = (name: string) => {
  const section = screen.getByRole('heading', { name }).closest('.go-section');
  if (!(section instanceof HTMLElement)) throw new Error('no such part');
  return within(section);
};
/** The whole text of one of the four cards. */
const card = (name: string) => screen.getByText(name).parentElement?.textContent;

/** The part of the page where it is decided. */
const decision = () => screen.getByRole('group', { name: /^Raise the ad budget/ });

async function open(id = 'ad-budget') {
  const page = renderAt(`/inbox/${id}`);
  await screen.findByRole('heading', { level: 1, name: whole[id]?.question ?? '' });
  // Nobody presses anything in the first moment.
  await pass(600);
  return page;
}

/** Those that the owner sees. The field for asking first waits hidden for an undo. */
const brand = () =>
  [...document.querySelectorAll('.go-btn-brand')].filter((one) => one.closest('[hidden]') === null);

test('R1-Question: everything there is to decide it, in the order of the frame', async () => {
  await open();
  screen.getByText('Clara (Ads manager), Invoice check. Asked today at 08:40.');
  expect(parts()).toEqual([
    'Clara suggests yes',
    'What you are deciding',
    'Proof',
    'If you say yes',
    'Last time',
    'Ask before you answer',
  ]);
  screen.getByText('needs your answer by 12:00');
  screen.getByText('Raise search ads from €450 to €600 a month, starting today.');
  expect(card('Why')).toContain('Social ads brought none in 30 days.');
  expect(card('What it costs')).toContain('The ad budget is then at 82% of its limit.');
  expect(card('With no answer')).toBe('With no answerClara keeps €450 and asks again on Monday.');
  expect(card('Answer by')).toMatch(/^Answer byToday, 12:001 hour 4[45] minutes left$/);
  // The older of the two, so that nothing looks newer than it is.
  part('Proof').getByText('From Google Ads and Stripe, updated 09:40.');
  expect(
    part('Proof')
      .getAllByRole('link')
      .map((link) => [link.textContent.trim(), link.getAttribute('href')]),
  ).toEqual([
    ['Open Google Ads', 'https://ads.example/1'],
    ['Open Stripe', 'https://pay.example/1'],
  ]);
  part('If you say yes').getByText('Pause the two weakest social ads');
  part('Last time').getByText(/It brought 3 customers in three weeks\./);
  expect(document.querySelectorAll('.go-btn-turn')).toHaveLength(1);
  // "Ask" at the field, as in the frame.
  expect(brand()).toHaveLength(1);
});

test('the answers come first by keyboard, after the way back', async () => {
  await open();
  const page = within(screen.getByRole('main'));
  const names = page.getAllByRole('button').map((button) => button.textContent);
  expect(names.slice(0, 3)).toEqual(['Inbox', 'Raise to €600', 'Keep €450']);
});

test('R1-Question-Next: no deadline, nothing to prove, and nothing to repeat', async () => {
  await open('price');
  screen.getByText('John (Manager), Shift swap. Asked yesterday at 16:05.');
  screen.getByText('needs your answer');
  expect(card('Answer by')).toBe('Answer byNo deadlineAsked 18 hours ago');
  expect(parts()).toEqual([
    'John suggests yes',
    'What you are deciding',
    'If you say yes',
    'Ask before you answer',
  ]);
  // R-05: only when the server offers it.
  expect(screen.queryByRole('checkbox')).toBeNull();
});

test.each([
  ['R1-Question-Answered', 'Raise to €600', 'yes', 'You said yes', 'Ad budget raised to €600.'],
  ['R1-Question-Kept', 'Keep €450', 'no', 'You said no', 'Ad budget stays at €450.'],
] as const)('%s', async (_, button, choice, title, toast) => {
  const { location } = await open();
  const next = whole.price;
  if (!next) throw new Error('no question');
  const question = 'Sign in to the price data again?';
  state.whole['price-data'] = { ...next, id: 'price-data', question };
  screen.getByRole('button', { name: button }).focus();
  press(button);
  await screen.findByRole('heading', { name: title });
  screen.getByText('This answer counts once.');
  screen.getByText(answers[`ad-budget ${choice}`]?.text ?? 'nothing');
  expect(screen.getByText(toast).closest('.go-toast')).toBeTruthy();
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: choice }]);
  // On the answer, and not on Undo: a key that is held down would take it back at once.
  expect(document.activeElement).toBe(decision());
  expect(document.activeElement?.textContent).toContain(title);
  expect(document.querySelector('.go-btn-turn')).toBeNull();
  expect(brand()).toHaveLength(1);
  press('Next question');
  // The first of those that still wait.
  await screen.findByRole('heading', { level: 1, name: question });
  expect(location()).toBe('/inbox/price-data');
});

test('"Always do this" is sent only when it was ticked, and says that it is a rule now', async () => {
  await open();
  fireEvent.click(screen.getByRole('checkbox', { name: /^Always do this/ }));
  press('Raise to €600');
  await screen.findByText('This is now a rule. You can take it back in Memory.');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes, always' }]);
  expect(screen.queryByText('This answer counts once.')).toBeNull();
});

test('R-05: a no is never made into a rule', async () => {
  await open();
  fireEvent.click(screen.getByRole('checkbox', { name: /^Always do this/ }));
  press('Keep €450');
  await screen.findByText('You said no');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'no' }]);
});

test('without another question the way on is Overview', async () => {
  state.inbox.open = state.inbox.open.filter(({ id }) => id === 'ad-budget');
  const { location } = await open();
  press('Raise to €600');
  await screen.findByText('You said yes');
  await pass(100);
  expect(screen.queryByRole('button', { name: 'Next question' })).toBeNull();
  expect(brand()).toHaveLength(1);
  press('Back to Overview');
  await pass(100);
  expect(location()).toBe('/overview');
});

test.each(['.go-answered button', '.go-toast button'])(
  'R1-Question-Undone: %s opens the question again',
  async (which) => {
    await open();
    press('Raise to €600');
    await screen.findByText('You said yes');
    const undo = document.querySelector<HTMLElement>(which);
    if (!undo) throw new Error('nothing to press');
    undo.focus();
    await pass(600);
    fireEvent.click(undo);
    await screen.findByText('Undone. The question is open again.');
    screen.getByRole('heading', { name: 'Clara suggests yes' });
    expect(state.asked.at(-1)).toEqual({ path: 'undo ad-budget', body: null });
    expect(document.activeElement).toBe(decision());
  },
);

test('R-08: the way back closes after ten minutes', async () => {
  await open();
  press('Raise to €600');
  await screen.findByText('You said yes');
  await pass(9 * 60_000);
  expect(document.querySelector('.go-answered button')).toBeTruthy();
  await pass(62_000);
  expect(document.querySelector('.go-answered button')).toBeNull();
  screen.getByText('You said yes');
});

test('R1-Question-Failed: the choice is still there, and goes out only when asked', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      state.asked.push({ path: 'lost', body: null });
      return HttpResponse.error();
    }),
  );
  fireEvent.click(screen.getByRole('checkbox', { name: /^Always do this/ }));
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  screen.getByText('The connection dropped at 10:15. Your choice is still here.');
  screen.getByRole('heading', { name: 'Clara suggests yes' });
  expect(document.activeElement).toBe(decision());
  await pass(61_000);
  expect(state.asked).toHaveLength(1);
  answering(fake);
  await pass(600);
  press('Send again');
  await screen.findByText('You said yes');
  expect(state.asked.at(-1)).toEqual({ path: 'answer ad-budget', body: 'yes, always' });
});

test('an answer that arrived is believed, also when the word of it was lost', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      const [question, answered] = [state.whole['ad-budget'], answers['ad-budget yes']];
      if (question && answered) question.answered = { ...answered, choice: 'yes', always: false };
      return HttpResponse.error();
    }),
  );
  press('Raise to €600');
  await screen.findByText('You said yes');
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
});

test('nothing is called done before the server says so, and nothing is sent twice', async () => {
  await open();
  let sent = 0;
  server.use(
    http.post('*/api/v1/questions/:id/answer', async () => {
      sent += 1;
      await delay(3000);
      const [question, answered] = [state.whole['ad-budget'], answers['ad-budget yes']];
      if (question && answered) question.answered = { ...answered, choice: 'yes', always: false };
      return HttpResponse.json(answered);
    }),
  );
  const yes = screen.getByRole('button', { name: 'Raise to €600' });
  fireEvent.click(yes);
  fireEvent.click(yes);
  await pass(100);
  fireEvent.click(yes);
  expect(screen.queryByText('You said yes')).toBeNull();
  await pass(3500);
  screen.getByText('You said yes');
  expect(sent).toBe(1);
});

test('R-07: a question whose time ran out says so and takes no answer', async () => {
  const question = state.whole['ad-budget'];
  if (!question) throw new Error('no question');
  question.expired = {
    at: '2026-12-25T10:00:00+02:00',
    text: 'Clara kept €450 and asks again on Monday.',
  };
  await open();
  screen.getByText('This question expired today at 10:00');
  screen.getByText('Clara kept €450 and asks again on Monday.');
  expect(screen.queryByRole('button', { name: 'Raise to €600' })).toBeNull();
});

test('the way back leads to the inbox', async () => {
  const { location } = await open();
  press('Inbox');
  await pass(200);
  expect(location()).toBe('/inbox');
});

test('a question that does not exist leads to the inbox', async () => {
  const { location } = renderAt('/inbox/none');
  await screen.findByText('Ask buyers for €190 a month?');
  expect(location()).toBe('/inbox');
});

test('a server that does not answer can be tried again', async () => {
  server.use(http.get('*/api/v1/questions/:id', away));
  renderAt('/inbox/ad-budget');
  await screen.findByText('Connection lost');
  server.use(http.get('*/api/v1/questions/:id', () => HttpResponse.json(state.whole['ad-budget'])));
  press('Try again');
  await screen.findByRole('heading', { level: 1, name: 'Raise the ad budget from €450 to €600?' });
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('a proof that is no web address is not a link', async () => {
  const question = state.whole['ad-budget'];
  if (!question) throw new Error('no question');
  question.proof = [{ label: 'Bad', url: 'javascript:alert(1)', updatedAt: question.askedAt }];
  await open();
  expect(part('Proof').queryByRole('link')).toBeNull();
});

test('leaving while an answer is under way does not let another one out', async () => {
  const { location } = await open();
  let sent = 0;
  server.use(
    http.post('*/api/v1/questions/:id/answer', async () => {
      sent += 1;
      await delay(3000);
      return HttpResponse.error();
    }),
  );
  press('Raise to €600');
  await pass(100);
  press('Inbox');
  await screen.findByText('Ask buyers for €190 a month?');
  expect(location()).toBe('/inbox');
  // The inbox shows it as under way, and gives no button for a no.
  expect(document.querySelector('.go-answered')?.textContent).toBe('Raise to €600');
  expect(screen.queryByRole('button', { name: 'Keep €450' })).toBeNull();
  await pass(3500);
  // And it says there that the answer did not arrive.
  screen.getByText('Your answer was not saved');
  expect(sent).toBe(1);
});

/** Loses one answer, and then works again. */
async function loseOne(button: string) {
  server.use(http.post('*/api/v1/questions/:id/answer', away, { once: true }));
  press(button);
  await screen.findByText('Your answer was not saved');
}
const always = () => screen.getByRole<HTMLInputElement>('checkbox', { name: /^Always do this/ });

test('R-05: "Send again" makes a rule only when the box is ticked now', async () => {
  await open();
  fireEvent.click(always());
  await loseOne('Raise to €600');
  expect(always().checked).toBe(true);
  fireEvent.click(always());
  await pass(600);
  press('Send again');
  await screen.findByText('This answer counts once.');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('"Send again" sends a no as a no', async () => {
  await open();
  await loseOne('Keep €450');
  await pass(600);
  press('Send again');
  await screen.findByText('You said no');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'no' }]);
});

test('the box still shows what was chosen after leaving and coming back', async () => {
  const { follow } = await open();
  fireEvent.click(always());
  await loseOne('Raise to €600');
  press('Inbox');
  await screen.findByText('Ask buyers for €190 a month?');
  follow('/inbox/ad-budget');
  await screen.findByText('What you are deciding');
  expect(always().checked).toBe(true);
});

test('R-05: an unticked box stays unticked after leaving and coming back', async () => {
  const { follow } = await open();
  fireEvent.click(always());
  await loseOne('Raise to €600');
  fireEvent.click(always());
  press('Inbox');
  await screen.findByText('Ask buyers for €190 a month?');
  follow('/inbox/ad-budget');
  await screen.findByText('What you are deciding');
  expect(always().checked).toBe(false);
  await pass(600);
  press('Send again');
  await screen.findByText('This answer counts once.');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('R-05: the inbox shows no box, so an answer with a rule is sent again only on its own page', async () => {
  const { location } = await open();
  fireEvent.click(always());
  await loseOne('Raise to €600');
  press('Inbox');
  await screen.findByText('Your answer was not saved');
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
  press('Details');
  await screen.findByText('What you are deciding');
  expect(location()).toBe('/inbox/ad-budget');
  expect(always().checked).toBe(true);
  expect(state.asked).toEqual([]);
});

test.each(['Raise to €600', 'Send again'])(
  'R-05: "%s" makes no rule once the server no longer offers one',
  async (button) => {
    await open();
    fireEvent.click(always());
    if (button === 'Send again') await loseOne('Raise to €600');
    const question = state.whole['ad-budget'];
    if (question) question.always = null;
    await pass(31_000);
    expect(screen.queryByRole('checkbox')).toBeNull();
    press(button);
    await screen.findByText('This answer counts once.');
    expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
  },
);

test('after Undo the box is empty again, as in the frame', async () => {
  await open();
  fireEvent.click(always());
  press('Raise to €600');
  await screen.findByText('You said yes');
  await pass(600);
  fireEvent.click(document.querySelector('.go-answered button') ?? document.body);
  await screen.findByText('Undone. The question is open again.');
  expect(always().checked).toBe(false);
});

test('the page finds out by itself what the server knows', async () => {
  await open();
  // The word of the answer is lost, and so is the look after it.
  server.use(
    http.post('*/api/v1/questions/:id/answer', () => {
      const [question, answered] = [state.whole['ad-budget'], answers['ad-budget yes']];
      if (question && answered) question.answered = { ...answered, choice: 'yes', always: false };
      return HttpResponse.error();
    }),
    http.get('*/api/v1/questions/:id', away, { once: true }),
  );
  press('Raise to €600');
  await screen.findByText('Your answer was not saved');
  await pass(31_000);
  screen.getByText('You said yes');
  expect(screen.queryByText('Your answer was not saved')).toBeNull();
});

test('an Undo that fails says so, and stops saying it when its time is over', async () => {
  await open();
  press('Raise to €600');
  await screen.findByText('You said yes');
  await pass(8 * 60_000);
  server.use(http.post('*/api/v1/questions/:id/undo', away));
  await pass(600);
  fireEvent.click(document.querySelector('.go-answered button') ?? document.body);
  await screen.findByText('Your answer was not taken back');
  screen.getByText('It still counts.');
  await pass(3 * 60_000);
  expect(screen.queryByText('Your answer was not taken back')).toBeNull();
  screen.getByText('You said yes');
});

test('a session that ended is noticed at the answer', async () => {
  const { location } = await open();
  state.signedIn = false;
  server.use(http.post('*/api/v1/questions/:id/answer', () => problem(401, 'not-signed-in')));
  press('Raise to €600');
  await screen.findByLabelText('Email');
  expect(location()).toBe('/sign-in');
});

test('while an answer is under way its button can still be heard', async () => {
  await open();
  state.slow = 2000;
  press('Raise to €600');
  await pass(100);
  expect(screen.getByRole('status').textContent).toBe('Raise to €600');
  await pass(2500);
});

test('the keyboard goes on in the next question', async () => {
  state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'price-data');
  await open();
  press('Raise to €600');
  await screen.findByText('You said yes');
  await pass(200);
  const next = screen.getByRole('button', { name: 'Next question' });
  next.focus();
  fireEvent.click(next);
  await screen.findByRole('heading', { level: 1, name: 'Ask buyers for €190 a month?' });
  await pass(50);
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('R-05: a tick counts for the words that were ticked, and for no others', async () => {
  await open();
  fireEvent.click(always());
  const question = state.whole['ad-budget'];
  // Without a full stop, which the page adds.
  if (question) question.always = 'Let Clara move up to €5,000 a month without asking';
  await pass(31_000);
  screen.getByText(
    'Let Clara move up to €5,000 a month without asking. You can take this back in Memory.',
  );
  expect(always().checked).toBe(false);
  press('Raise to €600');
  await screen.findByText('This answer counts once.');
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('a double click on "Next question" does not answer that one', async () => {
  await open();
  state.inbox.open = state.inbox.open.filter(({ id }) => id !== 'price-data');
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await screen.findByText('You said yes');
  await pass(700);
  mouse(screen.getByRole('button', { name: 'Next question' }));
  await screen.findByRole('heading', { level: 1, name: 'Ask buyers for €190 a month?' });
  mouse(screen.getByRole('button', { name: 'Use €190' }));
  await pass(600);
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('a double click on an answer shows what became of it', async () => {
  const { location } = await open();
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await pass(150);
  mouse(screen.getByRole('button', { name: 'Next question' }));
  await pass(600);
  expect(location()).toBe('/inbox/ad-budget');
  screen.getByText('You said yes');
});

test('a quick Undo in the toast counts here too', async () => {
  await open();
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await pass(350);
  mouse(document.querySelector('.go-toast button'), [700, 850]);
  await screen.findByText('Undone. The question is open again.');
});

test('a question that is old says so, although the server answers', async () => {
  await open();
  server.use(http.get('*/api/v1/questions/:id', () => problem(500, 'server-error')));
  await pass(61_000);
  screen.getByText('Connection lost');
  screen.getByText('Showing what we knew at 10:15.');
});

test('a refusal says why here too (F44)', async () => {
  await open();
  server.use(
    http.post('*/api/v1/questions/:id/answer', () =>
      problem(409, 'question-changed', [
        'This question changed after it was asked',
        'It cannot be answered. The agent has to ask again.',
      ]),
    ),
  );
  press('Raise to €600');
  await screen.findByText(
    'This question changed after it was asked. It cannot be answered. The agent has to ask again.',
  );
  expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
});

test('a question that has just come takes no press here either', async () => {
  renderAt('/inbox/ad-budget');
  mouse(await screen.findByRole('button', { name: 'Raise to €600' }));
  await pass(300);
  expect(state.asked).toEqual([]);
  await pass(400);
  mouse(screen.getByRole('button', { name: 'Raise to €600' }));
  await pass(300);
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes' }]);
});

test('the box can be ticked and unticked as quickly as anyone likes', async () => {
  await open();
  for (const ticked of [true, false, true]) {
    mouse(always(), [230, 370]);
    expect(always().checked).toBe(ticked);
    await pass(80);
  }
});

test('an Undo that is refused says why here too', async () => {
  await open();
  press('Raise to €600');
  await screen.findByText('You said yes');
  await pass(600);
  server.use(
    http.post('*/api/v1/questions/:id/undo', () =>
      problem(409, 'undo-over', [
        'This can no longer be undone',
        'An answer can be undone for 10 minutes.',
      ]),
    ),
  );
  fireEvent.click(document.querySelector('.go-answered button') ?? document.body);
  await screen.findByText('This can no longer be undone. An answer can be undone for 10 minutes.');
});

test('a yes right after the box counts, although it stands close by', async () => {
  await open();
  mouse(screen.getByText('Always do this'), [300, 370]);
  await pass(150);
  mouse(screen.getByRole('button', { name: 'Raise to €600' }), [300, 348]);
  await pass(300);
  expect(state.asked).toEqual([{ path: 'answer ad-budget', body: 'yes, always' }]);
});
