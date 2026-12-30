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
