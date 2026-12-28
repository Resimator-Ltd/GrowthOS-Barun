import { type APIRequestContext, expect, type Page } from '@playwright/test';

declare const process: { env: Record<string, string | undefined> };

const mailbox = `${process.env.GROWTHOS_E2E_MAIL ?? 'http://localhost:24684'}/api/v1`;

/** Empties the mail catcher that stands in for the owner's inbox. */
export async function emptyMailbox(request: APIRequestContext) {
  await request.delete(`${mailbox}/messages`);
}

/** The link in the only mail there is. */
export async function linkFromMail(request: APIRequestContext): Promise<string> {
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

/** Signs in, as every journey of the owner begins. */
export async function signIn(page: Page, request: APIRequestContext) {
  await emptyMailbox(request);
  await page.goto('/sign-in');
  await page.getByLabel('Email').fill('owner@example.com');
  await page.getByRole('button', { name: 'Send me a sign-in link' }).click();
  await expect(page.getByRole('heading', { name: 'Check your email' })).toBeVisible();
  await page.goto(await linkFromMail(request));
  await page.getByRole('button', { name: 'Open the city' }).click();
  await expect(page).toHaveURL('/overview');
}
