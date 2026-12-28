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

  const link = await linkFromMail(request);
  await page.goto(link);
  await expect(page.getByRole('button', { name: 'Open the city' })).toBeVisible();
  await expectNoAccessibilityProblem(page);
  await page.keyboard.press('Tab');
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
