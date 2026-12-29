import AxeBuilder from '@axe-core/playwright';
import { expect, type Locator, type Page, test } from '@playwright/test';

import { log, propose, workIn } from './agent';
import { signIn } from './owner';

const question = 'Pay the printer €80 for flyers?';

/** What may be pink, as the design system lists it: the owner's turn, and nothing else (R-35). */
const mayBePink = [
  '.go-btn-turn',
  '.go-count',
  '.go-as-waiting i',
  '.go-tick.go-turn',
  '.go-isturn',
  '.go-mark',
  '.go-mine i',
].join();

/** Goes on with Tab until it is there, as someone without a mouse does. */
async function tabTo(page: Page, there: Locator) {
  for (let left = 60; left > 0; left -= 1) {
    if (await there.evaluate((one) => one === document.activeElement)) return;
    await page.keyboard.press('Tab');
  }
  throw new Error('Tab does not reach it');
}

/** Pink, blue and the accessibility rules, on what is open now. */
async function expectAsDesigned(page: Page) {
  const colours = await page.evaluate((allowed) => {
    const all = Array.from(document.querySelectorAll<HTMLElement>('.go, .go *'));
    const sample = document.createElement('i');
    sample.style.backgroundColor = 'var(--turn)';
    document.querySelector('.go')?.append(sample);
    const pink = getComputedStyle(sample).backgroundColor;
    sample.remove();
    const paints = ['backgroundColor', 'color', 'borderTopColor', 'fill'] as const;
    const wrong = all.filter(
      (one) =>
        !one.closest(allowed) &&
        ['', '::before', '::after'].some((part) => {
          const style = getComputedStyle(one, part || null);
          return paints.some((paint) => style[paint] === pink);
        }),
    );
    // A dialog is a view of its own.
    const view = document.querySelector('[role=dialog]') ?? document;
    return {
      pink,
      wrong: wrong.map((one) => one.className || one.tagName),
      // The field for asking first waits hidden while the question is answered.
      brand: Array.from(view.querySelectorAll('.go-btn-brand')).filter((one) =>
        one.checkVisibility(),
      ).length,
    };
  }, mayBePink);
  expect(colours.pink).not.toBe('rgba(0, 0, 0, 0)');
  expect(colours.wrong).toEqual([]);
  expect(colours.brand).toBeLessThanOrEqual(1);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
}

test('an agent asks, the owner says yes, it is done once, and a stop ends it', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  await signIn(page, request);
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') problems.push(message.text());
  });
  await expect(page.getByRole('heading', { name: 'Waiting for you' })).toBeVisible();
  await expectAsDesigned(page);
  await page.goto('/inbox');
  await expect(page.getByRole('heading', { level: 1, name: 'Inbox' })).toBeVisible();

  // The question comes at once to a page that is open. Nothing is paid by asking.
  const asked = page.getByRole('heading', { level: 3, name: question });
  // What was asked before is there already, so this one can only come by itself.
  await expect(page.getByRole('heading', { level: 3 }).first()).toBeVisible();
  await expect(asked).toBeHidden();
  expect(propose('flyers')).toEqual(['asked']);
  await expect(asked).toBeVisible({ timeout: 5000 });
  await expectAsDesigned(page);
  expect(workIn(11)).toEqual([]);

  // It is opened and answered by keyboard, here in the inbox.
  await tabTo(page, page.getByRole('link', { name: `Details: ${question}` }));
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: question })).toBeVisible();
  await expectAsDesigned(page);
  // Nobody reads a question in less than half a second, so an answer does not count before (F41).
  await page.waitForTimeout(600);
  await tabTo(page, page.getByRole('button', { name: 'Pay €80' }));
  const details = page.url();
  await page.goBack();
  await expect(asked).toBeVisible();
  await page.waitForTimeout(600);
  await tabTo(page, page.getByRole('button', { name: /^Pay €80/ }));
  await page.keyboard.press('Enter');
  await expect(
    page.getByRole('group', { name: question }).getByRole('button', { name: 'Undo' }),
  ).toBeVisible();
  await expectAsDesigned(page);
  await page.goto(details);
  await expect(page.getByText('You said yes')).toBeVisible();
  await expect(
    page.getByRole('group', { name: question }).getByRole('button', { name: 'Undo' }),
  ).toBeVisible();
  await expectAsDesigned(page);

  // For ten minutes it can be undone, so nothing is paid (R-08). Then it is paid once.
  expect(workIn(9)).toEqual([]);
  expect(workIn(11)).toEqual(['Printer 8000']);
  expect(workIn(30)).toEqual([]);
  expect(log('flyers')).toEqual(['proposed', 'decided', 'asked', 'approved', 'started', 'done']);

  await page.goto('/inbox');
  await expect(page.getByText('Flyers ordered for €80', { exact: true })).toBeVisible();

  // After the stop an agent cannot even ask (R-09).
  await page.goto('/settings');
  await page.getByRole('button', { name: 'Stop all agents' }).press('Enter');
  const sure = page.getByRole('dialog', { name: /^Stop all \d+ agents\?$/ });
  await sure.getByRole('button', { name: 'Stop all agents' }).press('Enter');
  await expect(
    page.getByRole('alert').filter({ hasText: /All \d+ agents are stopped/ }),
  ).toBeVisible();
  await expectAsDesigned(page);
  expect(propose('more flyers')).toEqual(['refused']);
  expect(log('more flyers')).toEqual(['proposed', 'decided']);
  await page.goto('/inbox');
  await expect(page.getByText('Flyers ordered for €80', { exact: true })).toBeVisible();
  await expect(asked).toBeHidden();
  expect(problems).toEqual([]);

  // The other journeys find the teams at work.
  await page.goto('/settings');
  const start = page.getByRole('button', { name: /^Start again/ });
  await expect(start.first()).toBeVisible();
  const show = page.getByRole('button', { name: 'Show', exact: true });
  if (await show.isVisible()) await show.click();
  for (let left = await start.count(); left > 0; left = await start.count()) {
    // While one start is on its way every button is off, and the list can shrink before its answer.
    await expect(start.first()).toBeEnabled();
    await start.first().press('Enter');
    await expect(start).toHaveCount(left - 1);
  }
});
