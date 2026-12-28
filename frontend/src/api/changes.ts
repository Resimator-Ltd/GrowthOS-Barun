import { type QueryClient, useMutationState, useQueryClient } from '@tanstack/react-query';

import { answerQuestion, inboxQuery, questionQuery, undoAnswer } from './inbox';
import type { Choice, Inbox, OpenQuestion } from './inbox-contract';
import { isSignedOut, NoAnswer, settingsQuery } from './settings';

/** The first part of the key of every answer and every Undo. The id of the question follows. */
const CHANGES = 'question-change';

type Asked = { kind: 'answer'; choice: Choice; always: boolean } | { kind: 'undo' };

/** The last thing that was asked of the server about a question, on whatever page. */
export type Change = Asked & {
  id: string;
  under: boolean;
  /** Why it did not happen, as far as is known. The server may know better. */
  failed: { at: Date; connection: boolean } | null;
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
            }
          : null,
    }),
  });
  return {
    /** The last change of this question, if there was one. */
    of: (id: string) => changes.findLast((change) => change.id === id),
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

/** The second half of a double click comes when the page has changed already, and Undo can stand where
 * the answer was. So soon after a change nobody has read what is there now. */
export const SAME_PRESS = 500;

/** When the last change of each question was over. */
const settled = new WeakMap<QueryClient, Map<string, number>>();

/** Asks for one change of a question, unless one is under way. Says whether it was made. */
async function ask(queries: QueryClient, id: string, asked: Asked): Promise<boolean> {
  const mutationKey = [CHANGES, id];
  if (queries.isMutating({ mutationKey }) > 0) return false;
  const over = settled.get(queries) ?? new Map<string, number>();
  settled.set(queries, over);
  if (performance.now() - (over.get(id) ?? -Infinity) < SAME_PRESS) return false;
  const change = queries.getMutationCache().build<null, Error, Asked, unknown>(queries, {
    mutationKey,
    networkMode: 'always',
    retry: false,
    // What failed is told until it is asked again, however long that takes.
    gcTime: Infinity,
    mutationFn: async () => {
      const [inbox, question] = [inboxQuery.queryKey, questionQuery(id).queryKey];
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
        );
        queries.setQueryData(question, (old) => old && { ...old, answered: null });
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
      );
      queries.setQueryData(
        question,
        (old) => old && { ...old, answered: { ...answered, choice, always } },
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
  } finally {
    over.set(id, performance.now());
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
