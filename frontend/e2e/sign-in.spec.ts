import AxeBuilder from '@axe-core/playwright';
import { type APIRequestContext, expect, type Page, test } from '@playwright/test';

const mailbox = 'http://localhost:8025/api/v1';

/** The link in the newest mail, from the mail catcher that stands in for the owner's inbox. */
async function linkFromMail(request: APIRequestContext): Promise<string> {
  await expect
    .poll(async () => {
      const list = (await (await request.get(`${mailbox}/messages`)).json()) as { total: number };
      return list.total;
    })
    .toBe(1);
  const mail = (await (await request.get(`${mailbox}/message/latest`)).json()) as { Text: string };
  const link = /http\S+/.exec(mail.Text);
  if (!link) throw new Error('the mail holds no link');
  return link[0];
}

async function expectNoAccessibilityProblem(page: Page) {
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
}

test('the owner signs in by keyboard, with the link from a real mail', async ({
  page,
  request,
}) => {
  await request.delete(`${mailbox}/messages`);
  const problems: string[] = [];
  page.on('pageerror', (error) => problems.push(error.message));

  // Whoever is not signed in ends up here, wherever they went.
  await page.goto('/');
  await expect(page).toHaveURL('/sign-in');
  await expect(page.getByRole('heading', { name: 'Sign in' })).toBeVisible();
  await expectNoAccessibilityProblem(page);

  await page.keyboard.press('Tab');
  await expect(page.getByLabel('Email')).toBeFocused();
  await page.keyboard.type('owner');
  await page.keyboard.press('Enter');
  await expect(page.getByText('This is not an email address. Check the spelling.')).toBeVisible();
  await expectNoAccessibilityProblem(page);

  await expect(page.getByLabel('Email')).toBeFocused();
  await page.keyboard.press('End');
  await page.keyboard.type('@example.com');
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: 'Send me a sign-in link' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Check your email' })).toBeVisible();
  await expectNoAccessibilityProblem(page);

  // The size of the frame, and large enough to press (R-39).
  expect((await page.getByRole('main').boundingBox())?.width).toBe(420);
  const another = await page.getByText('Use another address').boundingBox();
  expect(another?.height).toBeGreaterThanOrEqual(44);

  const link = await linkFromMail(request);
  // Pressing while the server is away says so, and the button keeps the focus.
  await page.goto(link);
  const open = page.getByRole('button', { name: 'Open the city' });
  await expect(open).toBeVisible();
  await page.route('**/api/v1/auth/session', (route) => route.abort());
  await open.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('Connection lost');
  await expect(open).toBeFocused();
  await expectNoAccessibilityProblem(page);
  await page.unroute('**/api/v1/auth/session');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL('/');

  // The session lasts, and the browser keeps it from every script.
  await page.reload();
  await expect(page).toHaveURL('/');
  expect(await page.evaluate(() => document.cookie)).toBe('');

  // The link is used up, also for the owner.
  await page.goto(link);
  await page.getByRole('button', { name: 'Open the city' }).click();
  await expect(page.getByRole('heading', { name: 'This link no longer works' })).toBeVisible();
  await expectNoAccessibilityProblem(page);
  expect(problems).toEqual([]);
});

test('without the server the page says so, and can be tried again by keyboard', async ({
  page,
}) => {
  let tries = 0;
  await page.route('**/api/v1/settings', (route) => {
    tries += 1;
    return route.abort();
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Connection lost' })).toBeVisible();
  await expectNoAccessibilityProblem(page);

  const button = page.getByRole('button', { name: 'Try again' });
  await page.keyboard.press('Tab');
  await expect(button).toBeFocused();
  for (const count of [2, 3]) {
    await page.keyboard.press('Enter');
    await expect.poll(() => tries).toBe(count);
    await expect(button).toBeFocused();
  }

  await page.unroute('**/api/v1/settings');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Sign in' })).toBeVisible();
});
