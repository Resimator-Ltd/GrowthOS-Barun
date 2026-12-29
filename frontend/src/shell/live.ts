import { type QueryClient, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';

import { askQuery } from '../api/asking';
import { factsQuery, inboxQuery } from '../api/inbox';
import { mapQuery } from '../api/map';
import type { paths } from '../api/schema';
import { settingsQuery } from '../api/settings';
import { stopQuery } from '../api/stop';
import { ASK_EVERY } from './connection';

const address: keyof paths = '/api/v1/events';

/** The shortest time between two rounds of asking, so that many events at once are few questions. */
const PAUSE = 250;

/** Every single task, the agents that work on them, the plan of a business, and the map, which says who is at what. They change
 * with every step, so nothing else is asked for then. */
const stepKeys = [
  ['task'],
  ['agent'],
  ['plan'],
  ['models'],
  ['access'],
  ['agent-models'],
  mapQuery.queryKey,
];

/** What an agent said to the owner, or does to find out. */
const talkKeys = [['talk'], askQuery.queryKey];

/** What the pages show of the questions and the agents. */
const watched = [
  inboxQuery.queryKey,
  factsQuery.queryKey,
  // Every single question.
  ['question'],
  stopQuery.queryKey,
];

/** Asks once for this, if the open page shows it, and waits for the answer. */
async function askOnce(queries: QueryClient, queryKey: readonly unknown[]) {
  const first = queries
    .getQueryCache()
    .findAll({ queryKey })
    .some(({ state }) => state.fetchStatus === 'fetching' && state.data === undefined);
  await queries.invalidateQueries({ queryKey });
  // The library does not ask anew while a first answer is on its way, and that one can be too old.
  if (first) await queries.invalidateQueries({ queryKey });
}

/** Asks again at once, and never twice at the same time. What comes meanwhile is one more round. */
function asker(queries: QueryClient, queryKey: readonly unknown[]) {
  let asking = false;
  let more = false;
  return async () => {
    more = true;
    if (asking) return;
    asking = true;
    while (more) {
      more = false;
      await askOnce(queries, queryKey);
      await new Promise((done) => setTimeout(done, PAUSE));
    }
    asking = false;
  };
}

/** Hears from the server that something changed, and asks for it, so that the owner does not wait for
 * the next time that the page asks by itself. That still goes on, because a stream can break without
 * a word. Only a page that is seen hears anything: a browser keeps few connections to one server. */
export function useLiveEvents(signedIn: boolean) {
  const queries = useQueryClient();
  useEffect(() => {
    if (!signedIn) return;
    let stream: EventSource | null = null;
    let later: ReturnType<typeof setTimeout> | undefined;

    // Each by itself, so that a slow answer about one does not hold up the others.
    const askers = watched.map((queryKey) => asker(queries, queryKey));
    const stepAskers = stepKeys.map((queryKey) => asker(queries, queryKey));
    const talkAskers = talkKeys.map((queryKey) => asker(queries, queryKey));
    const talked = () => {
      for (const ask of talkAskers) void ask();
    };
    const asked = () => {
      for (const ask of askers) void ask();
    };
    const stepped = () => {
      for (const ask of stepAskers) void ask();
    };
    const changed = () => {
      asked();
      // An agent waits or stands still, and so may its task.
      stepped();
    };
    const checkConnection = () => {
      void queries.invalidateQueries(settingsQuery);
    };
    const close = () => {
      clearTimeout(later);
      stream?.close();
      stream = null;
    };
    const open = () => {
      const opened = new EventSource(address);
      stream = opened;
      // Something may have happened before anyone listened.
      opened.addEventListener('open', () => {
        checkConnection();
        changed();
        talked();
      });
      opened.addEventListener('task.step', stepped);
      opened.addEventListener('talk.line', talked);
      for (const name of ['question.created', 'question.answered', 'agent.state', 'stop.changed']) {
        opened.addEventListener(name, changed);
      }
      opened.addEventListener('error', () => {
        checkConnection();
        // After a break the browser tries again by itself, and after a refusal it does not.
        if (opened.readyState !== EventSource.CLOSED) return;
        close();
        later = setTimeout(open, ASK_EVERY);
      });
    };
    const follow = () => {
      close();
      if (document.visibilityState !== 'hidden') open();
    };

    follow();
    document.addEventListener('visibilitychange', follow);
    return () => {
      document.removeEventListener('visibilitychange', follow);
      close();
    };
  }, [signedIn, queries]);
}
