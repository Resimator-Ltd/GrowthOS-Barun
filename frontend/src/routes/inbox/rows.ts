import type { AnsweredQuestion, Choice, OpenQuestion } from '../../api/inbox-contract';

/** What the owner said on this page, until it is left. */
export interface Given {
  question: OpenQuestion;
  choice: Choice;
  /** The questions that stood before it, so that it keeps its place. */
  before: string[];
  /** Nothing yet, what the server made of it, or that it did not arrive. */
  outcome:
    | { is: 'sending' }
    | { is: 'answered'; answered: AnsweredQuestion }
    | { is: 'lost'; at: Date; connection: boolean };
}

export interface Row {
  question: OpenQuestion;
  given?: Given;
}

/** The questions of the server, with the answered ones where they stood when they were open. */
export function rowsOf(open: OpenQuestion[], given: Given[]): Row[] {
  const rows: Row[] = open.map((question) => {
    const mine = given.find((one) => one.question.id === question.id);
    return mine ? { question, given: mine } : { question };
  });
  for (const mine of given) {
    if (rows.some((row) => row.question.id === mine.question.id)) continue;
    const places = rows.map((row) => row.question.id);
    const after = Math.max(-1, ...mine.before.map((id) => places.indexOf(id)));
    rows.splice(after + 1, 0, { question: mine.question, given: mine });
  }
  return rows;
}

/** Whether this row still waits for the owner. */
export function waits({ given }: Row): boolean {
  return !given || given.outcome.is === 'lost';
}
