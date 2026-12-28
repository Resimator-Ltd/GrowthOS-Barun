import type { AnsweredQuestion, Inbox, OpenQuestion } from '../../api/inbox-contract';

/** A question that was answered on this page, until it is left. */
export interface Kept {
  question: OpenQuestion;
  /** The questions that stood before it, so that it keeps its place. */
  before: string[];
}

export interface Row {
  question: OpenQuestion;
  /** What the server made of it. */
  answered?: AnsweredQuestion;
}

/** The questions that wait, and those answered here where they stood. Only the server says which one
 * is which: a kept one that it does not call answered is not shown as such. */
export function rowsOf({ open, answeredToday }: Inbox, kept: Kept[]): Row[] {
  const rows: Row[] = open.map((question) => ({ question }));
  for (const { question, before } of kept) {
    const answered = answeredToday.find(({ id }) => id === question.id);
    if (!answered || rows.some((row) => row.question.id === question.id)) continue;
    const places = rows.map((row) => row.question.id);
    const after = Math.max(-1, ...before.map((id) => places.indexOf(id)));
    rows.splice(after + 1, 0, { question, answered });
  }
  return rows;
}
