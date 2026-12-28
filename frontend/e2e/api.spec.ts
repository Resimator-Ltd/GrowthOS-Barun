import { expect, test } from '@playwright/test';

test('the page reaches the api through its own address', async ({ page }) => {
  await page.goto('/');
  const answer = await page.evaluate(async () => (await fetch('/api/v1/health')).json() as unknown);
  expect(answer).toEqual({ status: 'ok' });
});
