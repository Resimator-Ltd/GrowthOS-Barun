import { cleanup } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import { afterAll, afterEach, beforeAll, beforeEach, vi } from 'vitest';

import type { Facts, Inbox, WholeQuestion } from '../api/questions';
import type { OneAgent } from '../api/agents';
import type { components } from '../api/schema';
import type { OneTask } from '../api/tasks';
import { routeDay } from './business';
import { chart } from './chart';
import type { MemoryPage } from '../api/memory';
import { FakeEvents } from './events';
import { city } from './map';
import { access } from './access';
import { allModels, modelsOfClara } from './models';

type Problem = components['schemas']['Problem'];
type OwnerSettings = components['schemas']['OwnerSettings'];
type StopState = components['schemas']['StopState'];
type SettingsChange = components['schemas']['SettingsChange'];

export function problem(status: number, type: Problem['type'], says?: [string, string]) {
  // These words are not used: the page has its own, apart from refusals that the server explains. A test
  // would show it if they were.
  const [title, action] = says ?? ['The server said', 'something else'];
  const body: Problem = { type, title, action };
  return HttpResponse.json(body, { status });
}

const settings = (): OwnerSettings => ({
  look: 'day',
  language: 'en',
  email: 'owner@example.com',
});
const everyoneWorks = (): StopState => ({ stopped: 0, of: 0, stoppedAt: null, teams: [] });
/** R1-Overview-FirstDay. */
const firstDay = (): Facts => ({
  businesses: 0,
  agentsWorking: 1,
  chief: { name: 'Victoria', role: 'Chief', face: null },
});
const nothing = (): Inbox => ({ open: [], expired: [], answeredToday: [], rules: 0 });

/** Stands in for the server in every test of a file. */
export function fakeServer() {
  const state = {
    signedIn: true,
    settings: settings(),
    stop: everyoneWorks(),
    inbox: nothing(),
    facts: firstDay(),
    whole: {} as Record<string, WholeQuestion>,
    /** The only task there is. */
    task: null as OneTask | null,
    /** The only agent there is. */
    agent: null as OneAgent | null,
    chart: chart,
    map: city,
    memory: { all: [], conflicts: [], deleted: [] } as MemoryPage,
    models: allModels,
    access,
    /** How long an answer to a question takes. */
    slow: 0,
    /** What the server was asked, in order, apart from the settings. */
    asked: [] as { path: string; body: unknown }[],
  };
  const server = setupServer(
    http.get('*/api/v1/settings', () =>
      state.signedIn ? HttpResponse.json(state.settings) : problem(401, 'not-signed-in'),
    ),
    http.get('*/api/v1/questions', () =>
      state.signedIn ? HttpResponse.json(state.inbox) : problem(401, 'not-signed-in'),
    ),
    http.get('*/api/v1/overview', () =>
      state.signedIn ? HttpResponse.json(state.facts) : problem(401, 'not-signed-in'),
    ),
    http.get<{ id: string }>('*/api/v1/questions/:id', ({ params: { id } }) => {
      if (!state.signedIn) return problem(401, 'not-signed-in');
      const question = state.whole[id];
      return question ? HttpResponse.json(question) : problem(404, 'not-found');
    }),
    http.get('*/api/v1/questions/:id/ask', () => HttpResponse.json({ talk: null })),
    http.get<{ id: string }>('*/api/v1/tasks/:id', ({ params: { id } }) => {
      if (!state.signedIn) return problem(401, 'not-signed-in');
      return state.task?.id === id ? HttpResponse.json(state.task) : problem(404, 'not-found');
    }),
    http.get('*/api/v1/memory', () => HttpResponse.json(state.memory)),
    http.get('*/api/v1/access', () => HttpResponse.json(state.access)),
    http.get('*/api/v1/models', () => HttpResponse.json(state.models)),
    http.get('*/api/v1/agents/:id/models', () => HttpResponse.json(modelsOfClara)),
    http.get('*/api/v1/map', () => HttpResponse.json(state.map)),
    // A business that is on the map and has no plan yet.
    http.get<{ id: string }>('*/api/v1/businesses/:id/plan', ({ params: { id } }) => {
      const { production, industries, others } = state.map;
      const all = [...production, ...others, ...industries.flatMap((one) => one.businesses)];
      const business = all.find((one) => one.id === id);
      return business
        ? HttpResponse.json({ ...routeDay, id, name: business.name })
        : problem(404, 'not-found');
    }),
    http.get('*/api/v1/agents/chart', () => HttpResponse.json(state.chart)),
    http.get<{ id: string }>('*/api/v1/agents/:id', ({ params: { id } }) => {
      if (!state.signedIn) return problem(401, 'not-signed-in');
      return state.agent?.id === id ? HttpResponse.json(state.agent) : problem(404, 'not-found');
    }),
    http.patch('*/api/v1/settings', async ({ request }) => {
      const { look, language } = (await request.json()) as SettingsChange;
      state.settings = {
        look: look ?? state.settings.look,
        language: language ?? state.settings.language,
        email: state.settings.email,
      };
      return HttpResponse.json(state.settings);
    }),
    http.get('*/api/v1/stop-all', () =>
      state.signedIn ? HttpResponse.json(state.stop) : problem(401, 'not-signed-in'),
    ),
    http.delete('*/api/v1/auth/session', () => {
      state.signedIn = false;
      return new HttpResponse(null, { status: 204 });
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
  let testIsOver = new AbortController();
  beforeEach(() => {
    // Every request of a test ends with it, so that the next one cannot hear it.
    testIsOver = new AbortController();
    const { signal } = testIsOver;
    const send = globalThis.fetch;
    vi.spyOn(window, 'fetch').mockImplementation((request, init) =>
      send(request, { signal: init?.signal ? AbortSignal.any([init.signal, signal]) : signal }),
    );
    FakeEvents.install();
    state.signedIn = true;
    state.settings = settings();
    state.stop = everyoneWorks();
    state.inbox = nothing();
    state.facts = firstDay();
    state.whole = {};
    state.task = null;
    state.models = allModels;
    state.access = access;
    state.agent = null;
    state.slow = 0;
    state.asked = [];
  });
  afterEach(async () => {
    cleanup();
    testIsOver.abort();
    // What was waiting for an answer hears that there is none, and may still ask once more.
    for (let turn = 0; turn < 3; turn += 1) await new Promise((done) => setTimeout(done));
    vi.restoreAllMocks();
    window.localStorage.clear();
    server.resetHandlers();
  });
  afterAll(() => {
    server.close();
  });
  return { server, state };
}
