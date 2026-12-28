import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

import { log, propose, workIn } from './agent';
import { signIn } from './owner';

const question = 'Pay the printer €80 for flyers?';

async function expectNoAccessibilityProblem(page: Page) {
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
  await expectNoAccessibilityProblem(page);
  await page.goto('/inbox');
  await expect(page.getByRole('heading', { level: 1, name: 'Inbox' })).toBeVisible();

  // The question comes at once to a page that is open. Nothing is paid by asking.
  const asked = page.getByRole('heading', { level: 3, name: question });
  // What was asked before is there already, so this one can only come by itself.
  await expect(page.getByRole('heading', { level: 3 }).first()).toBeVisible();
  await expect(asked).toBeHidden();
  expect(propose('flyers')).toEqual(['asked']);
  await expect(asked).toBeVisible({ timeout: 5000 });
  await expectNoAccessibilityProblem(page);
  expect(workIn(11)).toEqual([]);

  // It is opened and answered by keyboard.
  await page.getByRole('link', { name: `Details: ${question}` }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1, name: question })).toBeVisible();
  await expectNoAccessibilityProblem(page);
  // Nobody reads a question in less than half a second, so an answer does not count before (F41).
  await page.waitForTimeout(600);
  await page.getByRole('button', { name: 'Pay €80' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByText('You said yes')).toBeVisible();
  await expect(
    page.getByRole('group', { name: question }).getByRole('button', { name: 'Undo' }),
  ).toBeVisible();
  await expectNoAccessibilityProblem(page);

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
  await expectNoAccessibilityProblem(page);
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
    await start.first().press('Enter');
    await expect(start).toHaveCount(left - 1);
  }
});
