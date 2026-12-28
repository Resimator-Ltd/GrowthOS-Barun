import { type QueryClient, useMutationState, useQueryClient } from '@tanstack/react-query';

import type { Failure } from './ask';
import { answerQuestion, inboxQuery, questionQuery, undoAnswer } from './inbox';
import type { Choice, Inbox, OpenQuestion } from './questions';
import { isSignedOut, NoAnswer, settingsQuery } from './settings';

/** The first part of the key of every answer and every Undo. The id of the question follows. */
const CHANGES = 'question-change';

type Asked = { kind: 'answer'; choice: Choice; always: boolean } | { kind: 'undo' };

/** The last thing that was asked of the server about a question, on whatever page. */
export type Change = Asked & {
  id: string;
  under: boolean;
  /** Why it did not happen, as far as is known. The server may know better. */
  failed: {
    at: Date;
    connection: boolean;
    /** What the server said about it, when it refused. */
    reason: string | null;
    /** The server would refuse it again. */
    final: boolean;
    /** The server said that the question is no longer open. */
    closed: boolean;
  } | null;
};

/** What the pages say about a question is only ever what the server said, kept in the queries. This
 * tells what is under way and what failed. It outlives the page, so nobody can answer twice by
 * leaving and coming back. */
export function useChanges() {
  const queries = useQueryClient();
  const changes = useMutationState({
    filters: { mutationKey: [CHANGES] },
    select: ({ options, state }): Change => ({
      ...(state.variables as Asked),
      id: String(options.mutationKey?.[1]),
      under: state.status === 'pending',
      failed:
        state.status === 'error'
          ? {
              at: new Date(state.submittedAt),
              connection: state.error instanceof NoAnswer && state.error.failure === 'no-answer',
              reason: state.error instanceof NoAnswer ? state.error.reason : null,
              final: is(state.error, 'already-answered', 'question-expired', 'question-changed'),
              closed: is(state.error, 'already-answered', 'question-expired'),
            }
          : null,
    }),
  });
  return {
    /** The last change of this question, if there was one. */
    of: (id: string): Change | undefined => {
      const last = changes.findLast((change) => change.id === id);
      const inbox = queries.getQueryState(inboxQuery.queryKey);
      // It was closed then, and is open now, so what was said about it is no longer true.
      const openAgain =
        last?.failed?.closed &&
        inbox?.data?.open.some((one) => one.id === id) &&
        inbox.dataUpdatedAt > last.failed.at.getTime();
      return openAgain ? undefined : last;
    },
    /** Those that failed, the last one of each question. */
    failed: changes.filter(
      (change, place) =>
        change.failed && !changes.slice(place + 1).some((later) => later.id === change.id),
    ),
    answer: (id: string, choice: Choice, always = false) =>
      ask(queries, id, { kind: 'answer', choice, always }),
    undo: (id: string) => ask(queries, id, { kind: 'undo' }),
  };
}

function is(error: unknown, ...failures: Failure[]): boolean {
  return error instanceof NoAnswer && failures.includes(error.failure);
}

/** Asks for one change of a question, unless one is under way. Says whether it was made. */
async function ask(queries: QueryClient, id: string, asked: Asked): Promise<boolean> {
  const mutationKey = [CHANGES, id];
  if (queries.isMutating({ mutationKey }) > 0) return false;
  const change = queries.getMutationCache().build<null, Error, Asked, unknown>(queries, {
    mutationKey,
    networkMode: 'always',
    retry: false,
    // What failed is told until it is asked again, however long that takes.
    gcTime: Infinity,
    mutationFn: async () => {
      const [inbox, question] = [inboxQuery.queryKey, questionQuery(id).queryKey];
      // One change makes the rest of what is known no newer.
      const [inboxTime, questionTime] = [inbox, question].map((key) => ({
        updatedAt: queries.getQueryState(key)?.dataUpdatedAt ?? Date.now(),
      }));
      if (asked.kind === 'undo') {
        const now = await undoAnswer(id);
        queries.setQueryData(
          inbox,
          (old): Inbox | undefined =>
            old && {
              ...old,
              open: withOne(old.open, id, now.open),
              answeredToday: old.answeredToday.filter((one) => one.id !== id),
            },
          inboxTime,
        );
        queries.setQueryData(question, (old) => old && { ...old, answered: null }, questionTime);
        return null;
      }
      const { choice, always } = asked;
      const answered = await answerQuestion(id, choice, always);
      queries.setQueryData(
        inbox,
        (old): Inbox | undefined =>
          old && {
            ...old,
            open: old.open.filter((one) => one.id !== id),
            answeredToday: [answered, ...old.answeredToday.filter((one) => one.id !== id)],
          },
        inboxTime,
      );
      queries.setQueryData(
        question,
        (old) => old && { ...old, answered: { ...answered, choice, always } },
        questionTime,
      );
      return null;
    },
    // It is not over before the server was asked what is true now. The word of a change can be lost
    // although it was made. It also ends every reading that began before the change.
    onSettled: async (_, problem) => {
      if (isSignedOut(problem)) void queries.refetchQueries(settingsQuery);
      await Promise.all([
        queries.invalidateQueries(inboxQuery),
        queries.invalidateQueries(questionQuery(id)),
      ]);
    },
  });
  try {
    await change.execute(asked);
    return true;
  } catch {
    // Told by `failed` above.
    return false;
  }
}

/** Puts one question back where `now` has it. Nothing else is taken from there, because another
 * question can have changed in the meantime. */
function withOne(open: OpenQuestion[], id: string, now: OpenQuestion[]): OpenQuestion[] {
  const place = now.findIndex((one) => one.id === id);
  const mine = now[place];
  if (!mine || open.some((one) => one.id === id)) return open;
  const before = now.slice(0, place).map((one) => open.findIndex((other) => other.id === one.id));
  return open.toSpliced(Math.max(-1, ...before) + 1, 0, mine);
}
