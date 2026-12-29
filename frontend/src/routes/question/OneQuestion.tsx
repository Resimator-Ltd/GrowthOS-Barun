import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, Navigate, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useRef, useState } from 'react';

import { useChanges } from '../../api/changes';
import { inboxQuery, questionQuery } from '../../api/inbox';
import type { Choice, WholeQuestion } from '../../api/questions';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import {
  AgentName,
  Banner,
  Button,
  Checkbox,
  Face,
  PlanList,
  Question,
  Section,
  Skeleton,
  Toast,
} from '../../ui';
import '../inbox/inbox.css';
import { AskBack } from './AskBack';
import { NotSaved } from '../inbox/NotSaved';
import {
  goOnAt,
  useFocusAfterFailure,
  useNow,
  useToast,
  oldNews,
  type OldNews,
  useStoodStill,
} from '../../shell/page-parts';
import { dayName, deadline, howLong, timeOf } from '../../shell/when';
import './question.css';

export function OneQuestion({ id }: { id: string }) {
  const known = useQuery({
    ...questionQuery(id),
    refetchInterval: ASK_EVERY,
  });
  const { data, errorUpdateCount, refetch } = known;
  const navigate = useNavigate();
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  useFocusAfterFailure(failed);

  if (data) return <Loaded question={data} old={oldNews(known)} />;
  // An old link, or a question of someone else.
  if (data === null) return <Navigate to="/inbox" replace />;
  const back = {
    label: en.menu.inbox,
    onBack: () => {
      void navigate({ to: '/inbox' });
    },
  };
  return (
    <Page title={en.menu.inbox} back={back} busy={!failed} ownProblem>
      <Section>
        {failed ? (
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void refetch();
            }}
          />
        ) : (
          <Skeleton rows={3} />
        )}
      </Section>
    </Page>
  );
}

function Loaded({ question, old }: { question: WholeQuestion; old: OldNews }) {
  const { id, agent, about, expired } = question;
  const answered = question.answered ?? null;
  const navigate = useNavigate();
  const { data: inbox } = useQuery(inboxQuery);
  const now = useNow();
  const changes = useChanges();
  const [toast, setToast] = useToast<'answered' | 'undone'>();
  const top = useRef<HTMLDivElement>(null);
  const stoodStill = useStoodStill(id);
  const bar = useRef<HTMLDivElement>(null);

  const change = changes.of(id);
  const given = change?.kind === 'answer' ? change : null;
  const sending = given?.under ? given.choice : null;
  // A rule is made only by a box that is there and ticked at this moment, and for the words that stood
  // beside it when it was ticked (R-05).
  const [ticked, setTicked] = useTicked(id);
  const always = typeof question.always === 'string' && ticked === question.always;
  const inTime = answered !== null && new Date(answered.undoUntil) > now;
  const canUndo = inTime && !change?.under;

  // What is pressed goes. Not to the next button: a key that is held down would press it.
  async function answer(choice: Choice, asRule: boolean) {
    if (!stoodStill()) return;
    goOnAt(top.current);
    setToast(null);
    if (!(await changes.answer(id, choice, asRule))) return;
    setToast('answered');
    setTicked(null);
  }

  async function undo() {
    goOnAt(top.current);
    setToast(null);
    if (await changes.undo(id)) setToast('undone');
  }

  const next = inbox?.open.find((one) => one.id !== id);
  const until = question.expiresAt ? deadline(question.expiresAt, now) : null;

  let decision: ReactNode;
  if (answered) {
    decision = (
      <Section
        title={answered.choice === 'yes' ? en.question.saidYes : en.question.saidNo}
        note={answered.always ? en.question.isRule : en.question.countsOnce}
      >
        {inTime && change?.kind === 'undo' && change.failed && (
          <div className="inbox-lost">
            <Banner
              title={en.inbox.notUndone}
              tone="act"
              action={en.errors.tryAgain}
              onAction={() => {
                void undo();
              }}
            >
              {change.failed.reason ?? en.inbox.notUndoneText}
            </Banner>
          </div>
        )}
        <Question
          answered={answered.text}
          {...(canUndo && {
            onUndo: () => {
              void undo();
            },
          })}
        />
        <div className="question-answers">
          {next && (
            <Button
              variant="brand"
              onClick={() => {
                void navigate({ to: '/inbox/$questionId', params: { questionId: next.id } });
              }}
            >
              {en.question.next}
            </Button>
          )}
          <Button
            variant={next ? 'quiet' : 'brand'}
            onClick={() => {
              void navigate({ to: '/overview' });
            }}
          >
            {en.inbox.backToOverview}
          </Button>
        </div>
      </Section>
    );
  } else if (expired) {
    decision = (
      <Section>
        <Banner title={en.inbox.expired(dayName(expired.at, now), timeOf(expired.at))} tone="watch">
          {expired.text}
        </Banner>
      </Section>
    );
  } else {
    decision = (
      <>
        {given?.failed && (
          <Section>
            <NotSaved
              failed={given.failed}
              always={given.always}
              onSend={() => {
                void answer(given.choice, given.choice === 'yes' && always);
              }}
            />
          </Section>
        )}
        <Section title={en.question.suggestsYes(agent.name)}>
          <div className="question-who">
            <Face name={agent.name} size="md" {...(agent.face && { src: agent.face })} />
            <div>
              <AgentName name={agent.name} role={agent.role} />
              <p className="ty-small inbox-soft">{en.question.needsBy(until)}</p>
            </div>
          </div>
          <p className="ty-title-sm question-text">{question.recommendation}</p>
          <div className="question-answers">
            <Button
              variant="turn"
              busy={sending === 'yes'}
              disabled={sending === 'no'}
              onClick={() => {
                void answer('yes', always);
              }}
            >
              {question.yes}
            </Button>
            <Button
              variant="quiet"
              busy={sending === 'no'}
              disabled={sending === 'yes'}
              onClick={() => {
                void answer('no', false);
              }}
            >
              {question.no}
            </Button>
            <Button
              variant="quiet"
              icon="ask"
              onClick={() => {
                goOnAt(bar.current?.querySelector('input'));
              }}
            >
              {en.asking.ask(agent.name)}
            </Button>
          </div>
          {/* A button that is busy shows no words, so they are said here. */}
          {sending && (
            <span className="inbox-unseen" role="status">
              {question[sending]}
            </span>
          )}
          {question.always && (
            <div className="question-always">
              <Checkbox
                label={en.question.always}
                note={en.question.ruleNote(question.always)}
                checked={always}
                disabled={sending !== null}
                onChange={(on) => {
                  setTicked(on ? (question.always ?? null) : null);
                }}
              />
            </div>
          )}
        </Section>
      </>
    );
  }

  return (
    <Page
      old={old}
      title={question.question}
      note={en.question.asked(
        agent.name,
        agent.role,
        about.name,
        dayName(question.askedAt, now),
        timeOf(question.askedAt),
      )}
      back={{
        label: en.menu.inbox,
        onBack: () => {
          void navigate({ to: '/inbox' });
        },
      }}
    >
      <div className="go-withside">
        <div>
          <div
            ref={top}
            className="question-decision"
            role="group"
            aria-label={question.question}
            tabIndex={-1}
          >
            {decision}
          </div>
          <Deciding question={question} now={now} />
          {question.proof.length > 0 && <Proof question={question} now={now} />}
        </div>
        <div>
          {question.plan.length > 0 && (
            <Section title={en.question.ifYes}>
              <PlanList items={question.plan} />
            </Section>
          )}
          {question.lastTime && (
            <Section title={en.question.lastTime}>
              <p className="ty-ui">{question.lastTime}</p>
              <p className="inbox-link">
                <Link className="go-link" to="/memory">
                  {en.question.openInMemory}
                </Link>
              </p>
            </Section>
          )}
          <AskBack
            key={id}
            id={id}
            name={agent.name}
            isOpen={!answered && !expired}
            now={now}
            bar={bar}
          />
        </div>
      </div>
      {toast && (
        <div className="inbox-toast">
          {toast === 'answered' && answered ? (
            <Toast
              {...(canUndo && {
                action: en.inbox.undo,
                onAction: () => {
                  void undo();
                },
              })}
            >
              {en.inbox.sentence(answered.short)}
            </Toast>
          ) : (
            toast === 'undone' && <Toast>{en.question.undone}</Toast>
          )}
        </div>
      )}
    </Page>
  );
}

/** The words of the box that was ticked, as it was left. They are kept beside the answers, so that they
 * go with them. */
function useTicked(id: string) {
  const queries = useQueryClient();
  const key = ['ticked', id];
  const [ticked, setTicked] = useState(() => queries.getQueryData<string | null>(key) ?? null);
  const set = (words: string | null) => {
    queries.setQueryData(key, words);
    setTicked(words);
  };
  return [ticked, set] as const;
}

/** Why, cost, what happens with no answer, and by when: always shown (R-06). */
function Deciding({ question, now }: { question: WholeQuestion; now: Date }) {
  const { why, cost, ifNoAnswer, askedAt, expiresAt } = question;
  const card = (title: string, content: ReactNode) => (
    <div className="question-card">
      <p className="ty-small inbox-soft">{title}</p>
      {content}
    </div>
  );
  return (
    <Section title={en.question.deciding}>
      <div className="question-cards">
        {card(en.question.why, <p className="ty-ui">{why}</p>)}
        {card(en.question.cost, <p className="ty-ui">{cost}</p>)}
        {card(en.question.noAnswer, <p className="ty-ui">{asSentence(ifNoAnswer)}</p>)}
        {card(
          en.question.answerBy,
          !expiresAt ? (
            <>
              <p className="ty-figure-sm">{en.question.noDeadline}</p>
              <p className="ty-small inbox-soft">
                {en.question.askedAgo(howLong(new Date(askedAt), now))}
              </p>
            </>
          ) : (
            <>
              <p className="ty-figure-sm">
                {en.inbox.at(asSentence(dayName(expiresAt, now)), timeOf(expiresAt))}
              </p>
              {new Date(expiresAt) > now && (
                <p className="ty-small inbox-soft">
                  {en.question.left(howLong(now, new Date(expiresAt)))}
                </p>
              )}
            </>
          ),
        )}
      </div>
    </Section>
  );
}

function Proof({ question, now }: { question: WholeQuestion; now: Date }) {
  const { proof } = question;
  // The oldest one speaks for all of them, so that nothing looks newer than it is.
  const [oldest = question.askedAt] = proof
    .map(({ updatedAt }) => updatedAt)
    .sort((one, other) => Date.parse(one) - Date.parse(other));
  const day = dayName(oldest, now);
  return (
    <Section
      title={en.question.proof}
      note={en.question.proofFrom(
        proof.map(({ label }) => label).join(en.question.and),
        day === en.time.today ? null : day,
        timeOf(oldest),
      )}
      action={
        <div className="question-proof">
          {proof
            .filter(({ url }) => url.startsWith('https://'))
            .map(({ label, url }) => (
              <Button key={url} variant="plain" icon="link" size="sm" href={url}>
                {en.question.openProof(label)}
              </Button>
            ))}
        </div>
      }
    >
      {null}
    </Section>
  );
}

/** What goes on after a comma in the inbox stands alone here. */
function asSentence(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
