import { act, fireEvent, screen, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';

import type { OneTask } from '../../api/tasks';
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
  part('Proof').getByText('Comes when the task is done. So far: 37 of 40 scanned invoices import.');
  part('Why').getByText(/^Three customers reported it this week\./);
  part('Who').getByText('Did the work');
  part('Who').getByText('Checks the work');
  part('Cost').getByText('€1.40');
  part('Cost').getByText('38 min');
  // What needs a model, a business page or a call comes with its own step.
  for (const name of ['Ask Erik', 'See the 3 reports', 'Do this differently next time']) {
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
  screen.getByText('"Test with Swedish invoices too." Erik starts again in a moment.');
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
  state.task.sentBack = { ...tasks.sentBack.sentBack, undoUntil: null };
  FakeEvents.live[0]?.says('task.step');
  await pass(300);
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  screen.getByText('"Test with Swedish invoices too." Erik is working on it again.');
  screen.getByText(/Sent back by you at 10:10\.$/);
});

test('Undo goes when its time is over, also while the message stands', async () => {
  await open(tasks.done);
  const undoUntil = new Date(Date.now() + 4000).toISOString();
  const sentBack = { ...tasks.sentBack.sentBack, undoUntil };
  server.use(
    http.post('*/api/v1/tasks/:id/send-back', () => {
      state.task = { ...tasks.sentBack, sentBack };
      return HttpResponse.json(state.task);
    }),
  );
  await sendBack();
  button('Undo');
  await pass(6000);
  screen.getByText('Sent back to Erik.');
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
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
  const sentBack = { ...tasks.sentBack.sentBack, byOwner: false, undoUntil: null };
  await open({ ...tasks.running, sentBack });
  screen.getByText('Erik (Developer), Invoice check. Sent back by Maya at 10:10.');
  screen.getByText('Maya sent this back');
});

test('a task that waits for the owner leads to the inbox', async () => {
  const { location } = await open({ ...tasks.running, state: 'waiting' });
  screen.getByText('Erik (Developer), Invoice check. Needs your answer.');
  screen.getByText('Erik needs your answer');
  press('Open inbox');
  await pass(100);
  expect(location()).toBe('/inbox');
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
  await open({ ...tasks.running, about: null });
  screen.getByText('Erik (Developer). Running since 09:20.');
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
