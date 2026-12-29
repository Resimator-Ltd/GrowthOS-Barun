import { type QueryKey, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';

import { en } from '../messages/en';
import type { Failure } from './ask';
import { NoAnswer } from './settings';

/** Why something was not done. */
export interface NotDone {
  /** The words of the server when it refused, or else ours. */
  text: string;
  /** Whether the server said no. */
  refused: boolean;
  /** Whether it is certain that it was not done: the server said no, or it told how things are since.
   * Otherwise nobody knows, and the page has to say so. */
  certain: boolean;
  failure: Failure;
}

function reasonOf(error: unknown): Omit<NotDone, 'certain'> {
  if (!(error instanceof NoAnswer)) throw error;
  const { failure, reason } = error;
  if (reason !== null) return { text: reason, refused: true, failure };
  const text = failure === 'no-answer' ? en.errors.checkConnection : en.errors.tryLater;
  return { text, refused: false, failure };
}

/** Lets the owner change what a page shows under `queryKey`. Only what the server says is shown. */
export function useTell<Shown>(queryKey: QueryKey) {
  const queries = useQueryClient();
  const [busy, setBusy] = useState(false);

  /** Gives why it was not done, or null. When no answer came, the page asks how things are now, and
   * `arrived` tells whether it was done all the same. */
  async function tell(
    asked: Promise<Shown>,
    arrived: (after: Shown) => boolean,
  ): Promise<NotDone | null> {
    setBusy(true);
    try {
      const changed = await asked;
      // An answer can come late, after something else has changed it again. So the page asks how things are
      // now, and only shows this one when nobody answers that.
      await queries.refetchQueries({ queryKey });
      if (queries.getQueryState(queryKey)?.error) queries.setQueryData(queryKey, changed);
      return null;
    } catch (error) {
      const why = reasonOf(error);
      await queries.refetchQueries({ queryKey });
      // Without an answer this is an old copy, which knows nothing of what was asked.
      const isFresh = queries.getQueryState(queryKey)?.error === null;
      const after = isFresh ? queries.getQueryData<Shown | null>(queryKey) : null;
      if (!why.refused && after && arrived(after)) return null;
      return { ...why, certain: why.refused || isFresh };
    } finally {
      setBusy(false);
    }
  }

  return { busy, tell };
}
