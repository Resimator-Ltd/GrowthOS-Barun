import AxeBuilder from '@axe-core/playwright';
import { expect, type Page, test } from '@playwright/test';

import { signIn } from './owner';

const items = [
  ['Overview', 'Overview'],
  ['Map', 'Map'],
  ['Inbox', 'Inbox'],
  ['Calendar', 'Calendar'],
  ['Private', 'Private'],
  ['Ideas', 'Idea factory'],
  ['R&D', 'R&D lab'],
  ['Trading', 'Trading'],
  ['Finances', 'Finances'],
  ['Memory', 'Memory'],
  ['World map', 'World map'],
] as const;

async function expectNoAccessibilityProblem(page: Page) {
  // What still moves or fades has other colours.
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((animation) => animation.effect?.getComputedTiming().endTime !== Infinity)
        .map((animation) => animation.finished),
    ),
  );
  // The EmptyState of the design system has a third-level heading, straight under the title of the
  // page. See the known leftovers in design/README.md. Every other rule holds.
  const checker = new AxeBuilder({ page }).disableRules('heading-order');
  expect((await checker.analyze()).violations).toEqual([]);
}

test('the shell by keyboard, by day and by night, with and without the server', async ({
  page,
  request,
}) => {
  await signIn(page, request);
  // From here on, because before it the browser reports the 401 that sends it to sign in.
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error' || message.type() === 'warning') problems.push(message.text());
  });
  const menu = page.getByRole('navigation', { name: 'Main' });
  const heading = page.getByRole('heading', { level: 1 });

  // Every item of the menu, one Tab after the other.
  await page.reload();
  await expect(menu).toBeVisible();
  for (const [label, title] of items) {
    await page.keyboard.press('Tab');
    // The inbox also says how many questions wait.
    const name = label === 'Inbox' ? /^Inbox\s*\d+/ : label;
    const item = menu.getByRole('button', { name, exact: true });
    await expect(item).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(heading).toHaveText(title);
    await expect(item).toHaveAttribute('aria-current', 'page');
    expect((await item.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  }
  await expectNoAccessibilityProblem(page);

  // Any page by its name, with Ctrl K. Then back to the switch.
  await page.keyboard.press('Control+k');
  await page.keyboard.type('company');
  await expect(page.getByRole('option')).toHaveText([/Company chart/]);
  await expectNoAccessibilityProblem(page);
  await page.keyboard.press('Enter');
  await expect(heading).toHaveText('Company chart');
  await page.goBack();
  await expect(heading).toHaveText('World map');
  await menu.getByRole('button', { name: 'World map' }).focus();

  // Night, from the switch under the menu. It lasts after a reload.
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  const day = menu.getByRole('button', { name: 'Day', exact: true });
  await expect(day).toBeFocused();
  await expectNoAccessibilityProblem(page);
  await page.reload();
  await expect(day).toBeVisible();
  await menu.getByRole('button', { name: 'Settings' }).click();
  await expect(page).toHaveURL('/settings');
  await page.goBack();
  await expect(heading).toHaveText('World map');
  expect(problems).toEqual([]);

  // The server is away. The switch goes back, and the page says why.
  await page.route('**/api/v1/settings', (route) => route.abort());
  await day.click();
  const banner = page.getByRole('status');
  await expect(banner).toContainText(/Connection lost.*Showing what we knew at \d\d:\d\d\./);
  await expect(day).toBeVisible();
  await expectNoAccessibilityProblem(page);
  const again = banner.getByRole('button', { name: 'Try again' });
  expect((await again.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  await again.focus();
  await page.keyboard.press('Enter');
  await expect(again).toBeFocused();
  await page.unroute('**/api/v1/settings');
  await page.keyboard.press('Enter');
  await expect(banner).toBeHidden();
  await expect(page.getByRole('main')).toBeFocused();
  await day.click();
  await expect(menu.getByRole('button', { name: 'Night', exact: true })).toBeVisible();

  // An address that leads nowhere (F21), and a window that is lower than the menu.
  await page.goto('/nothing/here');
  await expect(page).toHaveURL('/overview');
  await page.setViewportSize({ width: 1000, height: 420 });
  await menu.getByRole('button', { name: 'Settings' }).click();
  await expect(heading).toHaveText('Settings');
});
