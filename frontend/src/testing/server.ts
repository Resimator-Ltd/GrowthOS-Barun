import { cleanup } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import { afterAll, afterEach, beforeAll, beforeEach } from 'vitest';

import type { components } from '../api/schema';

type Problem = components['schemas']['Problem'];
type OwnerSettings = components['schemas']['OwnerSettings'];
type SettingsChange = components['schemas']['SettingsChange'];

export function problem(status: number, type: Problem['type']) {
  // The words are not used: the page has its own. A test would show it if they were.
  const body: Problem = { type, title: 'The server said', action: 'something else' };
  return HttpResponse.json(body, { status });
}

/** Stands in for the server in every test of a file. */
export function fakeServer() {
  const state = {
    signedIn: true,
    settings: { look: 'day', language: 'en' } as OwnerSettings,
    /** What the server was asked, in order, apart from the settings. */
    asked: [] as { path: string; body: unknown }[],
  };
  const server = setupServer(
    http.get('*/api/v1/settings', () =>
      state.signedIn ? HttpResponse.json(state.settings) : problem(401, 'not-signed-in'),
    ),
    http.patch('*/api/v1/settings', async ({ request }) => {
      const { look, language } = (await request.json()) as SettingsChange;
      state.settings = {
        look: look ?? state.settings.look,
        language: language ?? state.settings.language,
      };
      return HttpResponse.json(state.settings);
    }),
    http.post('*/api/v1/auth/link', async ({ request }) => {
      state.asked.push({ path: 'link', body: await request.json() });
      return new HttpResponse(null, { status: 204 });
    }),
    http.post('*/api/v1/auth/session', async ({ request }) => {
      state.asked.push({ path: 'session', body: await request.json() });
      state.signedIn = true;
      return new HttpResponse(null, { status: 204 });
    }),
  );
  beforeAll(() => {
    server.listen({ onUnhandledFrame: 'error' });
  });
  beforeEach(() => {
    state.signedIn = true;
    state.settings = { look: 'day', language: 'en' };
    state.asked = [];
  });
  afterEach(() => {
    cleanup();
    window.localStorage.clear();
    server.resetHandlers();
  });
  afterAll(() => {
    server.close();
  });
  return { server, state };
}
