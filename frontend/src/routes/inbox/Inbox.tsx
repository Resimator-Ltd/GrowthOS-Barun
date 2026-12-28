import { useQuery } from '@tanstack/react-query';
import { Link, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef, useState } from 'react';

import { type Change, useChanges } from '../../api/changes';
import { inboxQuery } from '../../api/inbox';
import type {
  About,
  AnsweredQuestion,
  Choice,
  ExpiredQuestion,
  Inbox as Questions,
  OpenQuestion,
  QuestionFilter,
} from '../../api/questions';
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
import { goOnAt, useFocusAfterFailure, useNow, useToast, waitsForUs } from './page';
import { type Kept, type Row, rowsOf } from './rows';
import { dayName, deadline, timeOf } from './when';

export type Filter = 'all' | QuestionFilter;
export const filters: Filter[] = ['all', 'money', 'start', 'access'];

export function Inbox({ filter }: { filter: Filter }) {
  const { data, errorUpdateCount, refetch } = useQuery(inboxQuery);
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = !data && errorUpdateCount > 0;
  useFocusAfterFailure(failed);
  if (failed) {
    return (
      <NotLoaded
        onAgain={() => {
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
  const navigate = useNavigate();
  const now = useNow();
  const changes = useChanges();
  const [kept, setKept] = useState<Kept[]>([]);
  const [toast, setToast] = useToast<string>();
  const [cameBack, setCameBack] = useState<{ id: string } | null>(null);
  const page = useRef<HTMLDivElement>(null);

  const rowOf = (id: string) =>
    page.current?.querySelector<HTMLElement>(`[data-question="${CSS.escape(id)}"]`);

  // An Undo at the side opens a question that had no row. Whoever pressed it goes on there.
  useEffect(() => {
    if (cameBack && waitsForUs()) goOnAt(rowOf(cameBack.id));
  }, [cameBack]);

  const sending = (id: string) => {
    const change = changes.of(id);
    return change?.kind === 'answer' && change.under ? change : null;
  };
  const all = rowsOf(questions, kept);
  const counts = new Map(
    filters.map((one) => [one, all.filter((row) => isIn(one, row)).length] as const),
  );
  const shown = counts.get(filter) ? filter : 'all';
  const rows = all.filter((row) => isIn(shown, row));
  const waits = ({ question, answered }: Row) => !answered && !sending(question.id);
  const waiting = rows.filter(waits).length;

  async function answer(question: OpenQuestion, choice: Choice) {
    const places = all.map((row) => row.question.id);
    const mine = { question, before: places.slice(0, places.indexOf(question.id)) };
    // The button that was pressed goes. Not to the next button: a key that is held down would press it.
    goOnAt(rowOf(question.id));
    setKept((before) => [...before.filter((one) => one.question.id !== question.id), mine]);
    setToast(null);
    if (await changes.answer(question.id, choice)) setToast(question.id);
  }

  async function undo(id: string) {
    goOnAt(rowOf(id));
    setToast(null);
    await changes.undo(id);
    setCameBack({ id });
  }

  function undoable({ undoUntil }: AnsweredQuestion) {
    return new Date(undoUntil) > now;
  }
  const canUndo = (one: AnsweredQuestion) => undoable(one) && !changes.of(one.id)?.under;

  const answeredHere = questions.answeredToday.find(({ id }) => id === toast);
  // A failed Undo matters only while the answer still counts and could be taken back.
  const notUndone = changes.failed.filter(
    ({ id, kind }) =>
      kind === 'undo' && questions.answeredToday.some((one) => one.id === id && undoable(one)),
  );
  const expired = shown === 'all' ? questions.expired : [];
  const nothing = rows.length === 0 && expired.length === 0;

  return (
    <Page
      title={en.menu.inbox}
      note={noteOf({ shown, rows, waiting, waitingInAll: all.filter(waits).length, expired })}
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
          {notUndone.map(({ id, failed }) => (
            <Section key={id}>
              <Banner
                title={en.inbox.notUndone}
                tone="act"
                action={en.errors.tryAgain}
                onAction={() => {
                  void undo(id);
                }}
              >
                {failed?.reason ?? en.inbox.notUndoneText}
              </Banner>
            </Section>
          ))}
          {expired.map((one) => (
            <Expired key={one.id} question={one} now={now} />
          ))}
          {rows.map((row) => (
            <QuestionRow
              key={row.question.id}
              row={row}
              now={now}
              change={changes.of(row.question.id)}
              canUndo={canUndo}
              onOpen={() => {
                void navigate({
                  to: '/inbox/$questionId',
                  params: { questionId: row.question.id },
                });
              }}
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
                  canUndo(one) && (
                    <Button
                      size="sm"
                      onClick={() => {
                        void undo(one.id);
                      }}
                    >
                      {en.inbox.undo}
                      <span className="inbox-unseen">{en.inbox.undoWhat(one.short)}</span>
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
      {answeredHere && (
        <div className="inbox-toast">
          <Toast
            {...(canUndo(answeredHere) && {
              action: en.inbox.undo,
              onAction: () => {
                void undo(answeredHere.id);
              },
            })}
          >
            {en.inbox.sentence(answeredHere.short)}
          </Toast>
        </div>
      )}
    </Page>
  );
}

function isIn(filter: Filter, { question }: Row): boolean {
  return filter === 'all' || question.filter === filter;
}

function noteOf(page: {
  shown: Filter;
  rows: Row[];
  waiting: number;
  waitingInAll: number;
  expired: ExpiredQuestion[];
}): string {
  const { shown, rows, waiting, waitingInAll, expired } = page;
  if (shown !== 'all') return en.inbox.about[shown](waiting, waitingInAll);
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
  change: Change | undefined;
  canUndo: (answered: AnsweredQuestion) => boolean;
  onOpen: () => void;
  onAnswer: (choice: Choice) => void;
  onUndo: () => void;
}) {
  const { row, now, change, canUndo, onOpen, onAnswer, onUndo } = props;
  const { question, answered } = row;
  const given = change?.kind === 'answer' ? change : null;

  let content: ReactNode;
  if (answered) {
    content = <Question answered={answered.text} {...(canUndo(answered) && { onUndo })} />;
  } else if (given?.under) {
    content = <Question answered={question[given.choice]} />;
  } else {
    content = (
      <>
        {given?.failed && (
          <div className="inbox-lost">
            <Banner
              title={en.inbox.notSaved}
              tone="act"
              // An answer with a rule goes out only where the box for it can be seen (R-05).
              action={given.always ? en.inbox.details : en.inbox.sendAgain}
              onAction={() => {
                if (given.always) onOpen();
                else onAnswer(given.choice);
              }}
            >
              {given.failed.connection
                ? en.inbox.notSavedText(timeOf(given.failed.at))
                : (given.failed.reason ?? en.inbox.stillHere)}
            </Banner>
          </div>
        )}
        <Question
          wide
          question={question.question}
          why={question.why}
          name={question.agent.name}
          role={question.agent.role}
          {...(question.agent.face && { face: question.agent.face })}
          yes={question.yes}
          no={question.no}
          onYes={() => {
            onAnswer('yes');
          }}
          onNo={() => {
            onAnswer('no');
          }}
        />
        <div className="inbox-meta">
          <Icon name="clock" size={18} />
          <p className="ty-small">
            {en.inbox.asked(
              dayName(question.askedAt, now),
              timeOf(question.askedAt),
              question.expiresAt ? deadline(question.expiresAt, now) : null,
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
    <div
      className="go-section inbox-row"
      role="group"
      aria-label={question.question}
      tabIndex={-1}
      data-question={question.id}
    >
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
      {/* Nothing until something measured it. */}
      {about.health && <Health state={about.health} mark />}
      <p className="ty-ui-strong">{about.name}</p>
      {about.note !== '' && <p className="ty-small inbox-soft">{about.note}</p>}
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
