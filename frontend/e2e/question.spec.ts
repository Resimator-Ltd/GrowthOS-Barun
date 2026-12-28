import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

import { log, propose, workIn } from './agent';
import { signIn } from './owner';

const question = 'Pay the printer €80 for flyers?';

async function expectNoAccessibilityProblem(page: Page, leftOut: string[] = []) {
  const checker = new AxeBuilder({ page }).disableRules(leftOut);
  expect((await checker.analyze()).violations).toEqual([]);
}

test('an agent asks, the owner says yes, and it is done once', async ({ page, request }) => {
  test.setTimeout(90_000);
  await signIn(page, request);
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') problems.push(message.text());
  });
  // The EmptyState of the design system has a third-level heading, straight under the title of the
  // page. See the known leftovers in design/README.md.
  await expectNoAccessibilityProblem(page, ['heading-order']);
  await page.goto('/inbox');
  await expect(page.getByRole('heading', { level: 1, name: 'Inbox' })).toBeVisible();

  // The question comes to a page that is open. Nothing is paid by asking.
  const asked = page.getByRole('heading', { level: 3, name: question });
  await expect(asked).toBeHidden();
  expect(propose('flyers')).toEqual(['asked']);
  await expect(asked).toBeVisible({ timeout: 35_000 });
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
  expect(problems).toEqual([]);
});
