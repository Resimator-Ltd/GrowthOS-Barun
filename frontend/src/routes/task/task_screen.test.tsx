import { act, cleanup, fireEvent, screen, within } from '@testing-library/react';
import { delay, http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { OneTask } from '../../api/tasks';
import { agents } from '../../testing/agents';
import { FakeEvents } from '../../testing/events';
import { renderAt } from '../../testing/render';
import { fakeServer, problem } from '../../testing/server';
import { at0958, at1010, moved, tasks, working } from '../../testing/tasks';

const fake = fakeServer();
const { server, state } = fake;
beforeEach(() => {
  vi.useFakeTimers({ now: at1010, shouldAdvanceTime: true });
});
afterEach(() => {
  vi.useRealTimers();
});

const pass = (time: number) => act(() => vi.advanceTimersByTimeAsync(time));
const button = (name: string) => screen.getByRole('button', { name });
const press = (name: string) => {
  fireEvent.click(button(name));
};
const parts = () =>
  screen.getAllByRole('heading', { level: 2 }).map((heading) => heading.textContent);
const part = (name: string) => {
  const section = screen.getByRole('heading', { level: 2, name }).closest('.go-section');
  if (!(section instanceof HTMLElement)) throw new Error('no such part');
  return within(section);
};
const stepLines = () =>
  part('Steps taken')
    .getAllByRole('listitem')
    .map((line) => line.textContent);
/** What stands under "You sent this back". */
const sentBackSays = () => document.querySelector('main bdi')?.parentElement?.textContent;
const told = (path: string) => state.asked.filter((one) => one.path === path);

async function open(task: OneTask) {
  working(fake, task);
  const page = renderAt(`/task/${task.id}`);
  await screen.findByRole('heading', { level: 1, name: task.title });
  // Nobody presses anything in the first moment.
  await pass(600);
  return page;
}

test('R2-Task: a running task, with its current step in words', async () => {
  vi.setSystemTime(at0958);
  await open(tasks.running);
  screen.getByText('Erik (Developer), Invoice check. Running since 09:20.');
  expect(parts()).toEqual(['Steps taken', 'Proof', 'Why', 'Who', 'Cost']);
  expect(stepLines()).toEqual([
    expect.stringMatching(/^Read the 3 customer reports.*Erik, done$/),
    expect.stringMatching(/^Reproduce with 40 scanned invoices.*Erik, done$/),
    expect.stringMatching(/^Change how the scan is read.*Erik, done$/),
    expect.stringMatching(/^Run all 214 tests.*Erik, doing now$/),
    expect.stringMatching(/^Ship to customers.*Erik, after Maya checks, next$/),
  ]);
  part('Proof').getByText(
    'Comes when the task is done. So far: 37 of 40 scanned invoices import. From Test report, updated 09:57.',
  );
  part('Why').getByText(/^Three customers reported it this week\./);
  part('Who').getByText('Did the work');
  part('Who').getByText('Checks the work');
  part('Cost').getByText('€1.40');
  part('Cost').getByText('38 min');
  // What needs a model, a business page or a call comes with its own step.
  for (const name of ['See the 3 reports', 'Do this differently next time']) {
    expect(screen.queryByText(name)).toBeNull();
  }
  expect(screen.queryByRole('button', { name: 'Send it back' })).toBeNull();
});

test('a running task without any proof yet makes up no number', async () => {
  await open({ ...tasks.running, proof: [] });
  part('Proof').getByText('Comes when the task is done.');
});

test('R2-Task-Done: done, with a number, a link and a picture as proof', async () => {
  await open(tasks.done);
  screen.getByText('Erik (Developer), Invoice check. Done today at 10:05.');
  const proof = part('Proof');
  proof.getByText('An agent never says done without proof: a link, a number or a picture.');
  proof.getByText('40 of 40');
  proof.getByText('scanned invoices now import');
  proof.getByText('From Test report, updated 10:04.');
  proof.getByText('Test report, 214 of 214 passing');
  // What the picture shows is there in words. It is not loaded from where an agent says it is.
  proof.getByText('Before and after of one scanned invoice');
  expect(document.querySelector('main img[src^="http"]')).toBeNull();
  expect(proof.getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual([
    'https://github.com/example/runs/1',
    'https://files.example/before-and-after.png',
  ]);
  proof.getByRole('link', { name: 'Open in github.com' });
  expect(screen.getByRole('link', { name: 'Open the proof' }).getAttribute('href')).toBe(
    'https://github.com/example/runs/1',
  );
  part('Cost').getByText('45 min');
  expect(document.querySelectorAll('main .go-btn-brand')).toHaveLength(1);
});

test('proof that is only a number has nothing to open', async () => {
  await open({ ...tasks.done, proof: tasks.done.proof.slice(0, 1) });
  part('Proof').getByText('40 of 40');
  expect(screen.queryByRole('link', { name: 'Open the proof' })).toBeNull();
  button('Send it back');
});

test('an address that is not a safe one is never a link', async () => {
  const link = { kind: 'link' as const, label: 'Report', url: 'javascript:alert(1)' };
  await open({ ...tasks.done, proof: [link] });
  part('Proof').getByText('Report');
  expect(part('Proof').queryByRole('link')).toBeNull();
  expect(screen.queryByRole('link', { name: 'Open the proof' })).toBeNull();
});

test('R2-Task-Failed: why it failed, and another try', async () => {
  await open(tasks.failed);
  screen.getByText('Erik (Developer), Invoice check. Failed today at 09:58.');
  const banner = within(screen.getByRole('alert'));
  banner.getByText('Erik could not finish this');
  banner.getByText('3 of 40 scanned invoices still fail, all from one scanner brand.');
  expect(parts()).toEqual(['Steps taken', 'Why', 'Who', 'Cost']);
  press('Let Erik try again');
  await screen.findByText(/Running since 09:20\.$/);
  expect(told('try-again')).toEqual([{ path: 'try-again', body: { round: 1 } }]);
  expect(screen.queryByText('Erik could not finish this')).toBeNull();
  // The button is gone, so the keyboard goes on in the page.
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

test('R2-Task-SendBack: a dialog asks what should change', async () => {
  await open(tasks.done);
  press('Send it back');
  const dialog = screen.getByRole('dialog', { name: 'Send it back to Erik' });
  await pass(600);
  const field = within(dialog).getByLabelText('What should change?');
  within(dialog).getByText('Erik starts again in a few seconds. Until then you can undo it.');
  fireEvent.click(within(dialog).getByRole('button', { name: 'Send it back' }));
  // Nothing goes out without a word about what should change.
  within(dialog).getByText('Say what should change.');
  expect(told('send-back')).toEqual([]);
  fireEvent.click(within(dialog).getByRole('button', { name: 'Leave it done' }));
  expect(screen.queryByRole('dialog')).toBeNull();
  press('Send it back');
  expect(screen.getByLabelText<HTMLTextAreaElement>('What should change?').value).toBe('');
  expect(field).not.toBe(null);
});

async function sendBack(text = 'Test with Swedish invoices too.') {
  press('Send it back');
  const dialog = within(screen.getByRole('dialog'));
  fireEvent.change(dialog.getByLabelText('What should change?'), { target: { value: text } });
  fireEvent.click(dialog.getByRole('button', { name: 'Send it back' }));
  await pass(100);
}

test('R2-Task-SentBack: it says what was sent back, and can be undone', async () => {
  await open(tasks.done);
  await sendBack();
  expect(told('send-back')).toEqual([
    { path: 'send-back', body: { text: 'Test with Swedish invoices too.', round: 1 } },
  ]);
  expect(screen.queryByRole('dialog')).toBeNull();
  screen.getByText('Erik (Developer), Invoice check. Sent back by you at 10:10.');
  screen.getByText('You sent this back');
  expect(sentBackSays()).toBe('"Test with Swedish invoices too." Erik starts again in a moment.');
  expect(parts()).toEqual(['Steps taken', 'Why', 'Who', 'Cost']);
  screen.getByText('Sent back to Erik.');
  await pass(600);
  press('Undo');
  await screen.findByText('Undone. The task stays done.');
  expect(told('undo-send-back')).toEqual([{ path: 'undo-send-back', body: { round: 1 } }]);
  screen.getByText('Erik (Developer), Invoice check. Done today at 10:05.');
  part('Proof').getByText('40 of 40');
});

test('Undo is offered only as long as the server takes it', async () => {
  await open(tasks.done);
  await sendBack();
  button('Undo');
  // The agent was quicker than the page.
  state.task = { ...tasks.sentBack, state: 'running', round: 2, steps: tasks.running.steps };
  state.task.sentBack = { ...tasks.sentBack.sentBack, canUndo: false };
  FakeEvents.live[0]?.says('task.step');
  await pass(300);
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  expect(sentBackSays()).toBe('"Test with Swedish invoices too." Erik is working on it again.');
  screen.getByText(/Sent back by you at 10:10\.$/);
});

test('an Undo that comes too late says so', async () => {
  await open(tasks.done);
  await sendBack();
  await pass(600);
  server.use(http.post('*/api/v1/tasks/:id/undo-send-back', () => moved()));
  press('Undo');
  await screen.findByText('Your Undo came too late');
  screen.getByText('This task has moved on. Look at it again, then decide.');
});

/** The page is asked for as before. Only what the owner says does not arrive, or its answer. */
const lose = (path: string, change?: (task: OneTask) => OneTask) => {
  server.use(
    http.post(`*/api/v1/tasks/:id/${path}`, () => {
      if (change && state.task) state.task = change(state.task);
      return HttpResponse.error();
    }),
  );
};

test('an Undo that was lost can be pressed again', async () => {
  await open(tasks.done);
  await sendBack();
  await pass(600);
  lose('undo-send-back');
  press('Undo');
  await screen.findByText('It was not undone');
  screen.getByText('Check your connection, then try again.');
  server.resetHandlers();
  working(fake, state.task ?? tasks.sentBack);
  await pass(600);
  press('Try again');
  await screen.findByText('Undone. The task stays done.');
  expect(screen.queryByText('It was not undone')).toBeNull();
});

test('a lost Undo is told as too late once the agent has begun', async () => {
  await open(tasks.done);
  await sendBack();
  await pass(600);
  lose('undo-send-back');
  press('Undo');
  await screen.findByText('It was not undone');
  state.task = { ...tasks.sentBack, state: 'running', round: 2 };
  FakeEvents.live[0]?.says('task.step');
  await screen.findByText('Your Undo came too late');
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
});

/** Erik was quick, and has done it again. */
const again: OneTask = { ...tasks.done, round: 2, finishedAt: '2026-12-25T10:12:00+02:00' };

test('work that was done again is not called undone', async () => {
  await open(tasks.done);
  await sendBack();
  await pass(600);
  lose('undo-send-back', () => again);
  press('Undo');
  await screen.findByText('Your Undo came too late');
  expect(screen.queryByText('Undone. The task stays done.')).toBeNull();

  // The same when the page hears of it later.
  cleanup();
  await open(tasks.done);
  await sendBack();
  await pass(600);
  lose('undo-send-back');
  press('Undo');
  await screen.findByText('It was not undone');
  state.task = again;
  FakeEvents.live.at(-1)?.says('task.step');
  await screen.findByText('Your Undo came too late');
});

test('marks in the words of an agent do not turn ours around', async () => {
  const [number] = tasks.done.proof;
  if (number?.kind !== 'number') throw new Error('no number');
  await open({ ...tasks.done, proof: [{ ...number, source: '\u202eTest report' }] });
  part('Proof').getByText('From Test report, updated 10:04.');
});

test('without any answer the page says that nobody knows', async () => {
  const goOffline = () => {
    server.use(
      http.all('*/api/v1/tasks/:id', () => HttpResponse.error()),
      http.all('*/api/v1/tasks/:id/:what', () => HttpResponse.error()),
    );
  };
  await open(tasks.failed);
  goOffline();
  press('Let Erik try again');
  await screen.findByText('Erik may be working again');

  cleanup();
  server.resetHandlers();
  await open(tasks.done);
  goOffline();
  await sendBack();
  await screen.findByText('It may not have arrived. Check your connection, then try again.');

  cleanup();
  server.resetHandlers();
  await open(tasks.done);
  await sendBack();
  await pass(600);
  goOffline();
  press('Undo');
  await screen.findByText('Your Undo may not have arrived');
});

test('what was undone on another page is no longer called sent back', async () => {
  await open(tasks.done);
  await sendBack();
  screen.getByText('Sent back to Erik.');
  state.task = tasks.done;
  FakeEvents.live[0]?.says('task.step');
  await vi.waitFor(() => {
    expect(screen.queryByText('Sent back to Erik.')).toBeNull();
  });
});

test('what did arrive is not called lost, when only the answer was', async () => {
  await open(tasks.failed);
  lose('try-again', (task) => ({ ...task, state: 'running', round: 2, failed: null }));
  press('Let Erik try again');
  await screen.findByText(/Running since 09:20\.$/);
  expect(screen.queryByText('Erik did not start again')).toBeNull();

  cleanup();
  await open(tasks.done);
  lose('send-back', () => tasks.sentBack);
  await sendBack();
  await screen.findByText('Sent back to Erik.');
  expect(screen.queryByRole('dialog')).toBeNull();
  await pass(600);
  lose('undo-send-back', () => tasks.done);
  press('Undo');
  await screen.findByText('Undone. The task stays done.');
});

test('a dialog that is sending stays until it knows', async () => {
  await open(tasks.done);
  let answer: () => void = () => undefined;
  server.use(
    http.post('*/api/v1/tasks/:id/send-back', async () => {
      await new Promise<void>((done) => (answer = done));
      return HttpResponse.error();
    }),
  );
  await sendBack();
  await pass(600);
  fireEvent.keyDown(document, { key: 'Escape' });
  press('Leave it done');
  answer();
  await screen.findByText('It was not sent. Check your connection, then try again.');
  expect(screen.getByLabelText<HTMLTextAreaElement>('What should change?').value).toBe(
    'Test with Swedish invoices too.',
  );
});

test('the second half of a double click does not close the dialog', async () => {
  await open(tasks.done);
  press('Send it back');
  const scrim = document.querySelector('.go-scrim');
  if (!scrim) throw new Error('no dialog');
  fireEvent.mouseDown(scrim);
  screen.getByRole('dialog');
  await pass(600);
  fireEvent.mouseDown(scrim);
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('words that the server cannot use are not blamed on the connection', async () => {
  await open(tasks.done);
  const refuse = (status: number, type: 'unreadable-request' | 'server-error') => {
    server.use(http.post('*/api/v1/tasks/:id/send-back', () => problem(status, type)));
  };
  refuse(400, 'unreadable-request');
  await sendBack('👍');
  const dialog = within(screen.getByRole('dialog'));
  dialog.getByText('Say what should change.');
  refuse(500, 'server-error');
  await pass(600);
  fireEvent.click(dialog.getByRole('button', { name: 'Send it back' }));
  await screen.findByText('It was not sent. Try again in a few minutes.');
  // Too much is said, and not cut off.
  const long = 'Test it. '.repeat(250);
  fireEvent.change(dialog.getByLabelText('What should change?'), { target: { value: long } });
  await pass(600);
  fireEvent.click(dialog.getByRole('button', { name: 'Send it back' }));
  dialog.getByText('Use at most 2,000 letters.');
  expect(screen.getByLabelText<HTMLTextAreaElement>('What should change?').value).toBe(long);
});

test('what was written stays when it could not be sent', async () => {
  await open(tasks.done);
  server.use(http.post('*/api/v1/tasks/:id/send-back', () => HttpResponse.error()));
  await sendBack();
  const dialog = within(screen.getByRole('dialog'));
  dialog.getByText('It was not sent. Check your connection, then try again.');
  expect(dialog.getByLabelText<HTMLTextAreaElement>('What should change?').value).toBe(
    'Test with Swedish invoices too.',
  );
  screen.getByText(/Done today at 10:05\.$/);
});

test('a task that moved on meanwhile is not sent back', async () => {
  await open(tasks.done);
  state.task = { ...tasks.done, state: 'running', round: 2 };
  await sendBack();
  screen.getByText('It was not sent back');
  // The page shows at once where the task is now.
  await screen.findByText(/Running since 09:20\.$/);
  screen.getByText('This task has moved on. Look at it again, then decide.');
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('a try that does not begin says so, and can be pressed again', async () => {
  await open(tasks.failed);
  server.use(http.post('*/api/v1/tasks/:id/try-again', () => HttpResponse.error()));
  press('Let Erik try again');
  await screen.findByText('Erik did not start again');
  screen.getByText('Check your connection, then try again.');
  button('Let Erik try again');
});

test('what the checker sent back is told as such', async () => {
  const sentBack = { ...tasks.sentBack.sentBack, byOwner: false, canUndo: false };
  await open({ ...tasks.running, sentBack });
  screen.getByText('Erik (Developer), Invoice check. Sent back by Maya at 10:10.');
  screen.getByText('Maya sent this back');
});

test('a task that waits for the owner leads to the question', async () => {
  const { sentBack } = tasks.sentBack;
  const waiting: OneTask = { ...tasks.running, state: 'waiting', question: 'ad-budget', sentBack };
  const { location } = await open(waiting);
  screen.getByText('Erik (Developer), Invoice check. Needs your answer.');
  screen.getByText('Erik needs your answer');
  // Nobody works on it while it waits.
  screen.getByText('"Test with Swedish invoices too."');
  press('Open the question');
  await vi.waitFor(() => {
    expect(location()).toMatch(/^\/inbox/);
  });
});

test('a new step appears by itself', async () => {
  await open(tasks.running);
  state.task = {
    ...tasks.running,
    steps: tasks.running.steps.map((step, place) =>
      place === 3 ? { ...step, state: 'done' } : place === 4 ? { ...step, state: 'doing' } : step,
    ),
  };
  FakeEvents.live[0]?.says('task.step');
  await pass(300);
  expect(stepLines()[4]).toMatch(/doing now$/);
});

test('times of another day name the day, and long work has hours', async () => {
  vi.setSystemTime(new Date('2026-12-26T10:10:00+02:00'));
  await open({ ...tasks.done, cost: { ai: { cents: 123_456, currency: 'EUR' }, minutes: 175 } });
  screen.getByText(/Done yesterday at 10:05\.$/);
  part('Cost').getByText('€1,234.56');
  part('Cost').getByText('2 h 55 min');
});

test('work for no single business names none', async () => {
  await open({ ...tasks.running, business: null });
  screen.getByText('Erik (Developer). Running since 09:20.');
});

test.each([
  ['loads', () => delay('infinite')],
  ['did not load', () => HttpResponse.error()],
])('there is a way back while the page %s', async (_, answer) => {
  server.use(http.get('*/api/v1/tasks/:id', answer));
  const { location } = renderAt('/task/pdf-import');
  await pass(4_000);
  fireEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Overview' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/overview');
  });
});

test('R-09: a task that stands still is not called running', async () => {
  await open({ ...tasks.running, standsStill: true });
  screen.getByText(/Stopped or paused\. Started 09:20\.$/);
  expect(screen.queryByText(/Running since/)).toBeNull();
});

test('R-09: nobody is said to be at it again while it stands still', async () => {
  const back = { ...tasks.sentBack, standsStill: true };
  await open(back);
  expect(sentBackSays()).toBe('"Test with Swedish invoices too."');
  act(() => {
    fake.state.task = { ...back, state: 'running', round: 2 };
    FakeEvents.live[0]?.says('task.step');
  });
  await pass(600);
  expect(sentBackSays()).toBe('"Test with Swedish invoices too."');
});

test('Back leads to the business', async () => {
  const { location } = await open(tasks.running);
  fireEvent.click(screen.getByRole('button', { name: 'Invoice check' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/business/invoice-check');
  });
});

test('Back from work for no single business leads to the agent', async () => {
  fake.state.agent = { ...agents.working, id: 'erik', name: 'Erik' };
  const { location } = await open({ ...tasks.running, business: null });
  fireEvent.click(screen.getByRole('button', { name: 'Erik' }));
  await vi.waitFor(() => {
    expect(location()).toBe('/agent/erik');
  });
});

test('a task that is not there opens Overview (F21)', async () => {
  const { location } = renderAt('/task/gone');
  await vi.waitFor(() => {
    expect(location()).toBe('/overview');
  });
});

test('without the server the page says so, and comes after all', async () => {
  working(fake, tasks.done);
  server.use(http.get('*/api/v1/tasks/:id', () => problem(500, 'server-error')));
  renderAt('/task/pdf-import');
  await screen.findByText('Connection lost');
  server.use(http.get('*/api/v1/tasks/:id', () => HttpResponse.json(state.task)));
  press('Try again');
  await screen.findByRole('heading', { level: 1, name: tasks.done.title });
  expect(document.activeElement).toBe(screen.getByRole('main'));
});

/** Takes lessons, as the server does, and gives who follows them. */
const learning = () => {
  server.use(
    http.post<{ id: string }, { text: string; who: string }>(
      '*/api/v1/tasks/:id/lesson',
      async ({ request }) => {
        const body = await request.json();
        state.asked.push({ path: 'lesson', body });
        const who = {
          agent: { kind: 'agent', name: 'Erik' },
          business: { kind: 'business', name: 'Invoice check' },
          role: { kind: 'role', name: 'Developer' },
        }[body.who];
        return HttpResponse.json({ usedBy: who });
      },
    ),
  );
};
const askForLesson = async () => {
  press('Do this differently next time');
  await pass(600);
  return within(screen.getByRole('dialog', { name: 'Do this differently next time' }));
};
const write = (value: string) => {
  const words = screen.getByRole('textbox', { name: 'The lesson, in your words' });
  fireEvent.change(words, { target: { value } });
};

test.each([
  [null, 'business', 'Lesson saved for everyone in Invoice check.'],
  ['Erik', 'agent', 'Lesson saved for Erik.'],
  ['Every developer, in every business', 'role', 'Lesson saved for every developer.'],
])('R2-Task-Lesson: a lesson for %s', async (choice, who, said) => {
  learning();
  const { location } = await open(tasks.done);
  const asks = await askForLesson();
  asks.getByRole('group', { name: 'Who should follow it?' });
  expect(asks.getAllByRole('radio')).toHaveLength(3);
  expect(
    asks.getByRole<HTMLInputElement>('radio', { name: 'Everyone in Invoice check' }).checked,
  ).toBe(true);
  if (choice !== null) fireEvent.click(asks.getByRole('radio', { name: choice }));
  write('Test one invoice from each country.');
  fireEvent.click(asks.getByRole('button', { name: 'Save the lesson' }));
  await screen.findByText(said);
  expect(state.asked).toEqual([
    { path: 'lesson', body: { text: 'Test one invoice from each country.', who } },
  ]);
  expect(screen.queryByRole('dialog')).toBeNull();
  await pass(600);
  press('Open Memory');
  await vi.waitFor(() => {
    expect(location()).toBe('/memory');
  });
});

test('a task for no business offers no business', async () => {
  await open({ ...tasks.done, business: null, isInBusiness: false });
  const asks = await askForLesson();
  expect(asks.getAllByRole('radio').map((one) => one.closest('label')?.textContent)).toEqual([
    'Erik',
    'Every developer, in every business',
  ]);
  expect(asks.getByRole<HTMLInputElement>('radio', { name: 'Erik' }).checked).toBe(true);
});

test('for an agent of a shared team it is for the agent, unless the owner says otherwise', async () => {
  await open({ ...tasks.done, isInBusiness: false });
  const asks = await askForLesson();
  expect(asks.getByRole<HTMLInputElement>('radio', { name: 'Erik' }).checked).toBe(true);
  asks.getByRole('radio', { name: 'Everyone in Invoice check' });
});

test('a lesson without words, and one that did not arrive', async () => {
  await open(tasks.done);
  const asks = await askForLesson();
  fireEvent.click(asks.getByRole('button', { name: 'Save the lesson' }));
  await asks.findByText('Say what to do differently.');
  write('Test one invoice from each country.');
  server.use(http.post('*/api/v1/tasks/:id/lesson', () => HttpResponse.error()));
  fireEvent.click(asks.getByRole('button', { name: 'Save the lesson' }));
  // Sent twice it would stand there twice.
  await asks.findByText('It may not be saved. Look in Memory before you save it again.');
  server.use(http.post('*/api/v1/tasks/:id/lesson', () => problem(400, 'unreadable-request')));
  fireEvent.click(asks.getByRole('button', { name: 'Save the lesson' }));
  await asks.findByText('Say what to do differently.');
  fireEvent.click(asks.getByRole('button', { name: 'Close without saving' }));
  expect(screen.queryByRole('dialog')).toBeNull();
});
