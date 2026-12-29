import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

import { signIn } from './owner';

async function expectNoAccessibilityProblem(page: Page) {
  // A dialog that still appears has the contrast of nothing yet.
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((animation) => animation.effect?.getComputedTiming().endTime !== Infinity)
        .map((animation) => animation.finished),
    ),
  );
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
}

test('the owner stops all agents by keyboard and starts one team again', async ({
  page,
  request,
}) => {
  await signIn(page, request);
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(error.message));
  await page.goto('/settings');
  await expect(page.getByText('Signed in as owner@example.com.')).toBeVisible();
  await expectNoAccessibilityProblem(page);

  // The button that stops is the last one of the page.
  const stop = page.getByRole('button', { name: 'Stop all agents' });
  await page.getByRole('button', { name: 'Sign out' }).focus();
  await page.keyboard.press('Tab');
  await expect(stop).toBeFocused();
  expect((await stop.boundingBox())?.height).toBeGreaterThanOrEqual(44);

  // Enter opens the question, and Enter alone closes it again.
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: /^Stop all \d+ agents\?$/ });
  await expect(dialog).toBeVisible();
  await expectNoAccessibilityProblem(page);
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(stop).toBeFocused();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  await page.keyboard.press('Enter');
  await page.keyboard.press('Tab');
  await expect(dialog.getByRole('button', { name: 'Stop all agents' })).toBeFocused();
  await page.keyboard.press('Enter');
  const banner = page.getByRole('alert').filter({ hasText: /All \d+ agents are stopped/ });
  await expect(banner).toBeVisible();
  await expectNoAccessibilityProblem(page);

  // It holds after a reload, and by night too.
  const saved = page.waitForResponse((answer) => answer.request().method() === 'PATCH');
  await page.getByRole('radio', { name: 'Night', exact: true }).check();
  await saved;
  await page.reload();
  await expect(banner).toBeVisible();
  await expectNoAccessibilityProblem(page);

  const start = page.getByRole('button', { name: /^Start again/ });
  const teams = await start.count();
  expect(teams).toBeGreaterThan(1);
  await start.first().focus();
  await page.keyboard.press('Enter');
  await expect(page.getByText(/^\d+ of \d+ agents are stopped$/)).toBeVisible();
  await expect(stop).toBeEnabled();

  // Every team, one by one, until nothing of the stop is left. By keyboard, because two clicks in the
  // same place within half a second count as one.
  const show = page.getByRole('button', { name: 'Show', exact: true });
  if (await show.isVisible()) await show.click();
  for (let left = await start.count(); left > 0; left = await start.count()) {
    // While one start is on its way every button is off, and the list can shrink before its answer.
    await expect(start.first()).toBeEnabled();
    await start.first().press('Enter');
    await expect(start).toHaveCount(left - 1);
  }
  await expect(page.getByText(/agents are stopped/)).toBeHidden();
  await page.getByRole('radio', { name: 'Day', exact: true }).check();

  await page.getByRole('button', { name: 'Sign out' }).click();
  await expect(page).toHaveURL('/sign-in');
  await page.goto('/settings');
  await expect(page).toHaveURL('/sign-in');
  expect(problems).toEqual([]);
});
