import { expect, test } from '@playwright/test';

test('a browser that cannot read the program says so, and does not stay empty', async ({
  page,
}) => {
  // As an old browser does it: it stops at the first thing that it does not know.
  await page.route(/\/src\/messages\/en\.ts|\/assets\/index-[^/]+\.js/, (route) =>
    route.fulfill({ contentType: 'text/javascript', body: 'const (' }),
  );
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Growth OS did not start' })).toBeVisible({
    timeout: 12_000,
  });
  await expect(page.getByText(/update your browser/)).toBeVisible();
});

test('a browser that runs no scripts at all does not stay empty either', async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto('/');
  // Not at once, because every start takes a moment.
  await expect(page.getByRole('heading', { name: 'Growth OS did not start' })).toBeHidden();
  await expect(page.getByRole('heading', { name: 'Growth OS did not start' })).toBeVisible({
    timeout: 12_000,
  });
  await expect(page.getByText(/blocks scripts on this page/)).toBeVisible();
  await context.close();
});

test('a program that started is never told as one that did not', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Sign in' })).toBeVisible();
  await expect(page.getByText('Growth OS did not start')).toHaveCount(0);
});
