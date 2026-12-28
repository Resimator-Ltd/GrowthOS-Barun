import { defineConfig, devices } from '@playwright/test';

declare const process: { env: Record<string, string | undefined> };

// scripts/rehearse.sh names a server that runs already, with a certificate made for the day.
const { CI, GROWTHOS_CHROMIUM, GROWTHOS_E2E_URL } = process.env;

export default defineConfig({
  testDir: 'e2e',
  // One after the other, because the tests share one owner and one mailbox.
  workers: 1,
  // A test that needs a second try is a fault to find, so there is none.
  retries: 0,
  forbidOnly: CI !== undefined,
  reporter: 'list',
  use: {
    ...devices['Desktop Chrome'],
    baseURL: GROWTHOS_E2E_URL ?? 'http://localhost:24680',
    ignoreHTTPSErrors: GROWTHOS_E2E_URL !== undefined,
    // The width of the frames.
    viewport: { width: 1440, height: 900 },
    // For a machine that has a browser already.
    ...(GROWTHOS_CHROMIUM && { launchOptions: { executablePath: GROWTHOS_CHROMIUM } }),
  },
  ...(!GROWTHOS_E2E_URL && {
    webServer: {
      command: '../scripts/e2e-server.sh',
      // Through the page's own address, so both the page and the api are up.
      url: 'http://localhost:24680/api/v1/health',
      // The tests need the empty database that this server has, so never another one.
      reuseExistingServer: false,
      gracefulShutdown: { signal: 'SIGTERM', timeout: 10_000 },
      timeout: 120_000,
    },
  }),
});
