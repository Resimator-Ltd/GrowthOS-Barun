import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef, useState } from 'react';

import { answerQuestion, inboxQuery, undoAnswer } from '../../api/inbox';
import type {
  About,
  AnsweredQuestion,
  Choice,
  ExpiredQuestion,
  Inbox as Questions,
  OpenQuestion,
  QuestionFilter,
} from '../../api/inbox-contract';
import { isSignedOut, NoAnswer, settingsQuery } from '../../api/settings';
import { en } from '../../messages/en';
import { Page } from '../../shell/Page';
import {
  Banner,
  Button,
  EmptyState,
  Health,
  Icon,
  ListRow,
  Question,
  Section,
  Skeleton,
  Tabs,
  Toast,
} from '../../ui';
import './inbox.css';
import { type Given, type Row, rowsOf, waits } from './rows';
import { dayName, deadline, timeOf } from './when';

export type Filter = 'all' | QuestionFilter;
export const filters: Filter[] = ['all', 'money', 'start', 'access'];

/** How long the toast stays. The same Undo stands in the row and under "Answered today". */
const TOAST_FOR = 10_000;

export function Inbox({ filter }: { filter: Filter }) {
  const { data, error, refetch } = useQuery(inboxQuery);
  const askedAgain = useRef(false);

  // "Try again" goes when it worked. Whoever pressed it goes on in the page.
  useEffect(() => {
    if (!data || !askedAgain.current) return;
    askedAgain.current = false;
    document.querySelector('main')?.focus();
  }, [data]);

  if (error && !data) {
    return (
      <NotLoaded
        onAgain={() => {
          askedAgain.current = true;
          void refetch();
        }}
      />
    );
  }
  return data ? <Loaded questions={data} filter={filter} /> : <Loading />;
}

function Loading() {
  return (
    <Page title={en.menu.inbox} note={en.inbox.opening} busy>
      <div className="go-withside">
        <div>
          {[1, 2, 3].map((part) => (
            <Section key={part}>
              <Skeleton rows={3} faces />
            </Section>
          ))}
        </div>
        <div>
          <Section title={en.inbox.answeredToday}>
            <Skeleton rows={2} />
          </Section>
        </div>
      </div>
    </Page>
  );
}

/** R1-Inbox-Error, without the parts that it cannot know: what was answered, and a saved copy. */
function NotLoaded({ onAgain }: { onAgain: () => void }) {
  return (
    <Page title={en.menu.inbox} note={en.inbox.couldNotOpen} ownProblem>
      <div className="go-withside">
        <div>
          <Section>
            <Banner
              title={en.inbox.didNotLoad}
              tone="act"
              action={en.errors.tryAgain}
              onAction={onAgain}
            >
              {en.inbox.didNotLoadText}
            </Banner>
          </Section>
        </div>
        <div>
          <AlwaysYourTurn />
        </div>
      </div>
    </Page>
  );
}

function Loaded({ questions, filter }: { questions: Questions; filter: Filter }) {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const now = useNow();
  const [given, setGiven] = useState<Given[]>([]);
  const [toast, setToast] = useState<AnsweredQuestion | null>(null);
  const [notUndone, setNotUndone] = useState<string | null>(null);
  const page = useRef<HTMLDivElement>(null);
  const cameBack = useRef<string | null>(null);

  // The Undo that was pressed is gone. Whoever pressed it goes on at the question, or at the page when
  // the filter leaves the question out.
  useEffect(() => {
    if (cameBack.current === null) return;
    const question = page.current?.querySelector<HTMLElement>(
      `[data-question="${cameBack.current}"] .go-acts button`,
    );
    (question ?? page.current?.closest('main'))?.focus();
    cameBack.current = null;
  });

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => {
      setToast(null);
    }, TOAST_FOR);
    return () => {
      clearTimeout(timer);
    };
  }, [toast]);

  // The word of an answer can be lost although the answer arrived. Then the server tells it here.
  const told = given.map((mine) => {
    const answered = questions.answeredToday.find(({ id }) => id === mine.question.id);
    return answered && !stillOpen(questions, answered.id)
      ? { ...mine, outcome: { is: 'answered' as const, answered } }
      : mine;
  });
  const all = rowsOf(questions.open, told);
  const counts = new Map(
    filters.map((one) => [one, all.filter((row) => isIn(one, row)).length] as const),
  );
  const shown = counts.get(filter) ? filter : 'all';
  const rows = all.filter((row) => isIn(shown, row));
  const waiting = rows.filter(waits).length;

  function put(mine: Given) {
    setGiven((before) => [...before.filter((one) => one.question.id !== mine.question.id), mine]);
  }

  /** A failure can mean that nobody is signed in any more. The menu finds that out by asking. */
  function notice(problem: unknown) {
    if (isSignedOut(problem)) void queries.refetchQueries(settingsQuery);
  }

  async function answer(question: OpenQuestion, choice: Choice) {
    const places = all.map((row) => row.question.id);
    const mine = { question, choice, before: places.slice(0, places.indexOf(question.id)) };
    put({ ...mine, outcome: { is: 'sending' } });
    try {
      const answered = await answerQuestion(question.id, choice);
      put({ ...mine, outcome: { is: 'answered' as const, answered } });
      setToast(answered);
    } catch (problem) {
      const connection = problem instanceof NoAnswer && problem.failure === 'no-answer';
      put({ ...mine, outcome: { is: 'lost', at: new Date(), connection } });
      notice(problem);
    }
    await queries.invalidateQueries(inboxQuery);
  }

  async function undo(id: string) {
    setToast(null);
    setNotUndone(null);
    try {
      queries.setQueryData(inboxQuery.queryKey, await undoAnswer(id));
      setGiven((before) => before.filter((one) => one.question.id !== id));
      cameBack.current = id;
    } catch (problem) {
      setNotUndone(id);
      notice(problem);
      await queries.invalidateQueries(inboxQuery);
    }
  }

  const undoable = ({ undoUntil }: AnsweredQuestion) => new Date(undoUntil) > now;
  const expired = shown === 'all' ? questions.expired : [];
  const nothing = rows.length === 0 && expired.length === 0;

  return (
    <Page
      title={en.menu.inbox}
      note={noteOf({ shown, rows, all, waiting, expired })}
      actions={
        all.length > 0 && (
          <Tabs
            label={en.inbox.filter}
            items={filters
              .filter((one) => one === 'all' || counts.get(one))
              .map((one) => ({ value: one, label: en.inbox.filters[one](counts.get(one) ?? 0) }))}
            value={shown}
            onChange={(next) => {
              void navigate({
                to: '/inbox',
                search: next === 'all' ? {} : { filter: next as QuestionFilter },
              });
            }}
          />
        )
      }
    >
      <div ref={page} className="go-withside">
        <div>
          {notUndone && (
            <Section>
              <Banner
                title={en.inbox.notUndone}
                tone="act"
                action={en.errors.tryAgain}
                onAction={() => {
                  void undo(notUndone);
                }}
              >
                {en.inbox.notUndoneText}
              </Banner>
            </Section>
          )}
          {expired.map((one) => (
            <Expired key={one.id} question={one} now={now} />
          ))}
          {rows.map((row) => (
            <QuestionRow
              key={row.question.id}
              row={row}
              now={now}
              canUndo={undoable}
              onAnswer={(choice) => {
                void answer(row.question, choice);
              }}
              onUndo={() => {
                void undo(row.question.id);
              }}
            />
          ))}
          {nothing && (
            <Section>
              <EmptyState
                title={en.inbox.emptyTitle}
                icon="inbox"
                action={en.inbox.backToOverview}
                onAction={() => {
                  void navigate({ to: '/overview' });
                }}
              >
                {en.inbox.emptyText}
              </EmptyState>
            </Section>
          )}
        </div>
        <div>
          <Section title={en.inbox.answeredToday}>
            {questions.answeredToday.length === 0 && (
              <p className="ty-small inbox-soft">{en.inbox.nothingYet}</p>
            )}
            {questions.answeredToday.map((one) => (
              <ListRow
                key={one.id}
                title={one.short}
                note={en.inbox.at(one.about.name, timeOf(one.answeredAt))}
                end={
                  undoable(one) && (
                    <Button
                      size="sm"
                      onClick={() => {
                        void undo(one.id);
                      }}
                    >
                      {en.inbox.undo}
                    </Button>
                  )
                }
              />
            ))}
          </Section>
          {questions.rules > 0 && (
            <Section title={en.inbox.rules}>
              <p className="ty-ui">{en.inbox.rulesText(questions.rules)}</p>
              <p className="inbox-link">
                <Link className="go-link" to="/memory">
                  {en.inbox.seeRules}
                </Link>
              </p>
            </Section>
          )}
          <AlwaysYourTurn />
        </div>
      </div>
      {toast && (
        <div className="inbox-toast">
          <Toast
            action={en.inbox.undo}
            onAction={() => {
              void undo(toast.id);
            }}
          >
            {en.inbox.sentence(toast.short)}
          </Toast>
        </div>
      )}
    </Page>
  );
}

function stillOpen({ open }: Questions, id: string): boolean {
  return open.some((question) => question.id === id);
}

function isIn(filter: Filter, { question }: Row): boolean {
  return filter === 'all' || question.filter === filter;
}

function noteOf(page: {
  shown: Filter;
  rows: Row[];
  all: Row[];
  waiting: number;
  expired: ExpiredQuestion[];
}): string {
  const { shown, rows, all, waiting, expired } = page;
  if (shown !== 'all') return en.inbox.about[shown](waiting, all.filter(waits).length);
  if (expired.length > 0) return en.inbox.withExpired(waiting, expired.length);
  if (waiting === 0) return en.inbox.none;
  // "Oldest first" is no longer the whole truth when an answered one stands between them.
  return waiting === rows.length && waiting > 1
    ? en.inbox.manyInOrder(waiting)
    : en.inbox.many(waiting);
}

/** One question, from the moment it is asked until the page is left. */
function QuestionRow(props: {
  row: Row;
  now: Date;
  canUndo: (answered: AnsweredQuestion) => boolean;
  onAnswer: (choice: Choice) => void;
  onUndo: () => void;
}) {
  const { row, now, canUndo, onAnswer, onUndo } = props;
  const { question, given } = row;
  const outcome = given?.outcome;
  const part = useRef<HTMLDivElement>(null);
  const pressed = useRef(false);

  // The button that was pressed is gone. Whoever pressed it goes on at what stands there now.
  useEffect(() => {
    if (!pressed.current || !part.current) return;
    const { activeElement } = document;
    if (activeElement !== document.body && !part.current.contains(activeElement)) return;
    const next = part.current.querySelector<HTMLElement>('.go-answered button, .go-banner button');
    (next ?? part.current).focus();
    if (outcome?.is !== 'sending') pressed.current = false;
  }, [outcome?.is]);

  const answer = (choice: Choice) => {
    pressed.current = true;
    onAnswer(choice);
  };

  let content: ReactNode;
  if (given && outcome?.is === 'sending') {
    content = <Question answered={question[given.choice]} />;
  } else if (outcome?.is === 'answered') {
    const { answered } = outcome;
    content = <Question answered={answered.text} {...(canUndo(answered) && { onUndo })} />;
  } else {
    content = (
      <>
        {given && outcome?.is === 'lost' && (
          <div className="inbox-lost">
            <Banner
              title={en.inbox.notSaved}
              tone="act"
              action={en.inbox.sendAgain}
              onAction={() => {
                answer(given.choice);
              }}
            >
              {outcome.connection ? en.inbox.notSavedText(timeOf(outcome.at)) : en.inbox.stillHere}
            </Banner>
          </div>
        )}
        <Question
          wide
          question={question.question}
          why={question.why}
          name={question.agent.name}
          role={question.agent.role}
          {...(question.agent.face !== null && { face: question.agent.face })}
          yes={question.yes}
          no={question.no}
          onYes={() => {
            answer('yes');
          }}
          onNo={() => {
            answer('no');
          }}
        />
        <div className="inbox-meta">
          <Icon name="clock" size={18} />
          <p className="ty-small">
            {en.inbox.asked(
              dayName(question.askedAt, now),
              timeOf(question.askedAt),
              question.expiresAt === null ? null : deadline(question.expiresAt, now),
              question.ifNoAnswer,
            )}
          </p>
          <Link
            className="go-link"
            to="/inbox/$questionId"
            params={{ questionId: question.id }}
            aria-label={en.inbox.detailsOf(question.question)}
          >
            {en.inbox.details}
          </Link>
        </div>
      </>
    );
  }
  return (
    <div ref={part} className="go-section inbox-row" tabIndex={-1} data-question={question.id}>
      <AboutLine about={question.about} />
      {content}
    </div>
  );
}

function Expired({ question, now }: { question: ExpiredQuestion; now: Date }) {
  const { about, expiredAt, text } = question;
  // "See the task" comes with the tasks, in phase 2 (F16).
  return (
    <Section>
      <AboutLine about={about} />
      <Banner title={en.inbox.expired(dayName(expiredAt, now), timeOf(expiredAt))} tone="watch">
        {text}
      </Banner>
    </Section>
  );
}

function AboutLine({ about }: { about: About }) {
  return (
    <div className="inbox-about">
      <Health state={about.health} mark />
      <p className="ty-ui-strong">{about.name}</p>
      <p className="ty-small inbox-soft">{about.note}</p>
    </div>
  );
}

function AlwaysYourTurn() {
  return (
    <Section title={en.inbox.yourTurn}>
      <p className="ty-small inbox-soft">{en.inbox.yourTurnText}</p>
    </Section>
  );
}

/** The time, for "today" and for how long an answer can be undone. */
function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => {
      setNow(new Date());
    }, 5000);
    return () => {
      clearInterval(timer);
    };
  }, []);
  return now;
}
