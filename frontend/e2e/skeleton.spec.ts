import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

test('the page opens without an error, and anyone can use it', async ({ page }) => {
  const problems: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') problems.push(message.text());
  });
  page.on('pageerror', (error) => problems.push(error.message));
  page.on('requestfailed', (request) => problems.push(`${request.url()} failed`));

  await page.goto('/');
  await expect(page).toHaveTitle('Growth OS');
  await expect(page.getByRole('main')).toBeAttached();
  // The page has no heading until step 0.7 puts something on it. Then this exception goes.
  const checker = new AxeBuilder({ page }).disableRules('page-has-heading-one');
  expect((await checker.analyze()).violations).toEqual([]);
  expect(problems).toEqual([]);
});

test('the page reaches the api through its own address', async ({ page }) => {
  await page.goto('/');
  const answer = await page.evaluate(async () => (await fetch('/api/v1/health')).json() as unknown);
  expect(answer).toEqual({ status: 'ok' });
});
