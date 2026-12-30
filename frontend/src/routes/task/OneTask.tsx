import { useQuery } from '@tanstack/react-query';
import { Navigate, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useRef, useState } from 'react';

import type { Audience } from '../../api/memory';
import {
  type OneTask as Task,
  sendBack,
  type TaskProof,
  taskQuery,
  tryAgain,
  undoSendBack,
} from '../../api/tasks';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import {
  goOnAt,
  oldNews,
  type OldNews,
  useFocusAfterFailure,
  useNow,
  useToast,
} from '../../shell/page-parts';
import { dayName, timeOf } from '../../shell/when';
import {
  AgentRow,
  Banner,
  Button,
  FigureStrip,
  PlanList,
  Section,
  Skeleton,
  Toast,
} from '../../ui';
import { Lesson } from './Lesson';
import { SendBack } from './SendBack';
import './task.css';

export function OneTask({ id }: { id: string }) {
  const known = useQuery({ ...taskQuery(id), refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const back = useBack();
  useFocusAfterFailure(failed);

  if (data) return <Loaded task={data} old={oldNews(known)} />;
  // An old link leads where every address without a page leads (F21).
  if (data === null) return <Navigate to="/overview" replace />;
  return (
    <Page title={en.task.title} back={back} busy={!failed} ownProblem>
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
          <Skeleton rows={5} />
        )}
      </Section>
    </Page>
  );
}

/** To the business, as in the frame, and from work for no single one to whoever did it. */
function useBack(task?: Pick<Task, 'agent' | 'business'>) {
  const navigate = useNavigate();
  return {
    label: (task?.business ?? task?.agent)?.name ?? en.menu.overview,
    onBack: () => {
      if (!task) void navigate({ to: '/overview' });
      else if (task.business)
        void navigate({ to: '/business/$businessId', params: { businessId: task.business.id } });
      else void navigate({ to: '/agent/$agentId', params: { agentId: task.agent.id } });
    },
  };
}

/** Something that the owner asked for and that was not done. */
interface Refusal {
  title: string;
  text: string;
  /** Where the task was. Without a word from the server nobody knows whether it was done, so this is no
   * longer said once the task is somewhere else. Null when the server refused it. */
  unless: string | null;
  /** The try whose sending back was to be undone. */
  undoOf?: number;
}

/** Done in that same try. Done in a later one means that the agent did it again. */
const isUndone = ({ state, round }: Task, undoOf: number) => state === 'done' && round === undoOf;

const placeOf = ({ state, round }: Task) => `${state} ${String(round)}`;

function Loaded({ task, old }: { task: Task; old: OldNews }) {
  const { agent, checker, business, state } = task;
  const navigate = useNavigate();
  const back = useBack(task);
  const now = useNow();
  const top = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState(false);
  const [learning, setLearning] = useState(false);
  const [lesson, setLesson] = useToast<Audience>();
  const { busy, tell } = useTell<Task>(taskQuery(task.id).queryKey);
  const [notDone, setNotDone] = useState<Refusal | null>(null);
  const [toast, setToast] = useToast<'sent' | 'undone'>();

  function change(asked: Promise<Task>, arrived: (after: Task) => boolean) {
    setNotDone(null);
    setToast(null);
    return tell(asked, arrived);
  }

  /** Gives what is wrong, while what was written stays in the dialog. */
  async function onSend(text: string): Promise<string | null> {
    const why = await change(
      sendBack(task, text),
      (after) => after.sentBack?.byOwner === true && after.sentBack.text === text.trim(),
    );
    if (why && !why.refused) {
      const isAboutWords = why.failure === 'unreadable-request';
      if (isAboutWords) return en.task.sayWhat;
      return why.certain ? en.task.notSent(why.text) : en.task.maybeNotSent(why.text);
    }
    setAsking(false);
    goOnAt(top.current);
    if (why) setNotDone({ title: en.task.notSentBack, text: why.text, unless: null });
    else setToast('sent');
    return null;
  }

  async function onUndo() {
    goOnAt(top.current);
    const why = await change(undoSendBack(task), (after) => isUndone(after, task.round));
    if (!why) setToast('undone');
    else if (why.refused) setNotDone({ title: en.task.undoTooLate, text: why.text, unless: null });
    else {
      const unless = placeOf(task);
      const title = why.certain ? en.task.notUndone : en.task.maybeNotUndone;
      setNotDone({ title, text: why.text, unless, undoOf: task.round });
    }
  }

  async function onTryAgain() {
    const why = await change(tryAgain(task), (after) => after.round > task.round);
    if (!why) goOnAt(null);
    else {
      const unless = why.refused ? null : placeOf(task);
      const title = why.certain
        ? en.task.notStarted(agent.name)
        : en.agent.mayWorkAgain(agent.name);
      setNotDone({ title, text: why.text, unless });
    }
  }

  const { sentBack } = task;
  // It is said until the work is done, so also while the agent works on it again.
  const returned = state === 'done' || state === 'failed' ? null : sentBack;
  const by = returned?.byOwner ? en.task.you : checker.name;
  const canUndo = sentBack?.canUndo === true && !busy;
  const overtaken = notDone !== null && notDone.unless !== null && notDone.unless !== placeOf(task);
  const openable = state === 'done' ? task.proof.map(addressOf).find((url) => url) : undefined;

  let actions: ReactNode = null;
  if (state === 'done') {
    actions = (
      <>
        {openable && (
          <Button variant="brand" icon="link" href={openable}>
            {en.task.openProof}
          </Button>
        )}
        <Button
          onClick={() => {
            setAsking(true);
          }}
        >
          {en.task.sendBack}
        </Button>
        <Button
          onClick={() => {
            setLesson(null);
            setLearning(true);
          }}
        >
          {en.task.differently}
        </Button>
      </>
    );
  } else if (state === 'failed') {
    actions = (
      <Button
        variant="brand"
        busy={busy}
        onClick={() => {
          void onTryAgain();
        }}
      >
        {en.task.tryAgain(agent.name)}
      </Button>
    );
  }

  return (
    <Page
      old={old}
      title={task.title}
      note={en.task.note(
        agent.name,
        agent.role,
        business?.name ?? null,
        where(task, returned, by, now),
      )}
      back={back}
      actions={
        <>
          {actions}
          <Button
            icon="ask"
            onClick={() => {
              void navigate({ to: '/ask', search: { to: agent.id } });
            }}
          >
            {en.asking.ask(agent.name)}
          </Button>
        </>
      }
    >
      <div className="go-withside task">
        <div ref={top} tabIndex={-1} className="task-main">
          {notDone && !overtaken && (
            <Section>
              <Banner
                title={notDone.title}
                tone="act"
                {...(notDone.undoOf !== undefined &&
                  canUndo && {
                    action: en.errors.tryAgain,
                    onAction: () => {
                      void onUndo();
                    },
                  })}
              >
                {notDone.text}
              </Banner>
            </Section>
          )}
          {notDone?.undoOf !== undefined && overtaken && !isUndone(task, notDone.undoOf) && (
            <Section>
              <Banner title={en.task.undoTooLate} tone="act" />
            </Section>
          )}
          {task.failed !== null && (
            <Section>
              <Banner title={en.task.failed(agent.name)} tone="act">
                {task.failed}
              </Banner>
            </Section>
          )}
          {state === 'waiting' && (
            <Section>
              <Banner
                title={en.task.waits(agent.name)}
                tone="watch"
                {...(task.question !== null && {
                  action: en.task.openQuestion,
                  onAction: () => {
                    const questionId = task.question ?? '';
                    void navigate({ to: '/inbox/$questionId', params: { questionId } });
                  },
                })}
              />
            </Section>
          )}
          {returned && (
            <Section>
              <Banner title={en.task.sentThisBack(by)} tone="watch">
                {/* Whatever was written, it cannot turn our own words around. */}
                <bdi>{en.task.quoted(returned.text)}</bdi>
                {state === 'sentBack' && !task.standsStill && ` ${en.task.startsSoon(agent.name)}`}
                {state === 'running' && !task.standsStill && ` ${en.task.again(agent.name)}`}
              </Banner>
            </Section>
          )}
          <Section title={en.task.steps}>
            <PlanList items={task.steps} />
          </Section>
          {state === 'done' && (
            <Section title={en.task.proof} note={en.task.proofNote}>
              <div className="task-proof">
                {task.proof.map((proof, place) => (
                  <Proof key={place} proof={proof} now={now} />
                ))}
              </div>
            </Section>
          )}
          {state === 'running' && !returned && (
            <Section title={en.task.proof}>
              <p className="ty-small inbox-soft">{soFar(task.proof, now)}</p>
            </Section>
          )}
        </div>
        <div>
          <Section title={en.task.why}>
            <p className="ty-ui">{task.why}</p>
          </Section>
          <Section title={en.task.who}>
            <div className="task-who">
              {[
                { who: agent, task: en.task.did },
                { who: checker, task: en.task.checks },
              ].map(({ who, task: does }) => (
                <AgentRow
                  key={who.id}
                  {...named(who)}
                  task={does}
                  onSelect={() => {
                    void navigate({ to: '/agent/$agentId', params: { agentId: who.id } });
                  }}
                />
              ))}
            </div>
          </Section>
          <Section title={en.task.cost}>
            <FigureStrip
              columns={2}
              items={[
                { label: en.task.ai, value: money(task.cost.ai) },
                { label: en.task.time, value: en.time.worked(task.cost.minutes) },
              ]}
            />
          </Section>
        </div>
      </div>
      {asking && (
        <SendBack
          name={agent.name}
          busy={busy}
          onSend={onSend}
          onClose={() => {
            setAsking(false);
          }}
        />
      )}
      {learning && (
        <Lesson
          task={task}
          onSaved={(who) => {
            setLearning(false);
            setToast(null);
            setLesson(who);
          }}
          onClose={() => {
            setLearning(false);
          }}
        />
      )}
      {lesson && !toast && (
        <div className="inbox-toast">
          <Toast
            action={en.task.openMemory}
            onAction={() => {
              void navigate({ to: '/memory' });
            }}
          >
            {savedFor(lesson)}
          </Toast>
        </div>
      )}
      {/* Taken back on another page, it is no longer sent back. */}
      {toast && !(toast === 'sent' && state === 'done') && (
        <div className="inbox-toast">
          <Toast
            {...(toast === 'sent' &&
              canUndo && {
                action: en.inbox.undo,
                onAction: () => {
                  void onUndo();
                },
              })}
          >
            {toast === 'sent' ? en.task.sent(agent.name) : en.task.undone}
          </Toast>
        </div>
      )}
    </Page>
  );
}

function savedFor({ kind, name }: Audience): string {
  if (kind === 'business') return en.task.lessonForAllIn(name ?? '');
  return kind === 'role' ? en.task.lessonForRole(name ?? '') : en.task.lessonFor(name ?? '');
}

const named = ({ name, role, face }: Task['agent']) => ({ name, role, ...(face && { face }) });

/** Where the task is and since when. */
function where(task: Task, returned: Task['sentBack'], by: string, now: Date): string {
  const moment = (time: string) => {
    const day = dayName(time, now);
    return en.task.moment(day === en.time.today ? null : day, timeOf(time));
  };
  const { state, standsStill, startedAt, finishedAt } = task;
  if (state === 'waiting') return en.task.needsAnswer;
  if (returned) return en.task.sentBackBy(by, moment(returned.at));
  if (state === 'running') {
    const since = moment(startedAt);
    return standsStill ? en.task.standsStill(since) : en.task.runningSince(since);
  }
  const over = finishedAt ?? startedAt;
  const at = [dayName(over, now), timeOf(over)] as const;
  return state === 'failed' ? en.task.failedAt(...at) : en.task.doneAt(...at);
}

/** The proof there is before the work is done, with where it is from (R-16). */
function soFar(proof: TaskProof[], now: Date): string {
  const last = proof.findLast((one) => one.kind === 'number');
  if (!last) return en.task.proofLater;
  const number = plain(`${last.value} ${last.label}`);
  return `${en.task.proofLater} ${en.task.soFar(number)} ${sourceOf(last, now)}`;
}

/** Without the marks that turn the direction of writing, because this stands in a sentence of ours. */
const plain = (text: string) => text.replace(/[\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, '');

function sourceOf(proof: Extract<TaskProof, { kind: 'number' }>, now: Date): string {
  const day = dayName(proof.updatedAt, now);
  const from = day === en.time.today ? null : day;
  return en.question.proofFrom(plain(proof.source), from, timeOf(proof.updatedAt));
}

/** An agent gave the address, so it is a link only when it is a safe one. */
function addressOf(proof: TaskProof): string | null {
  if (proof.kind === 'number' || !URL.canParse(proof.url)) return null;
  return new URL(proof.url).protocol === 'https:' ? proof.url : null;
}

function Proof({ proof, now }: { proof: TaskProof; now: Date }) {
  const address = addressOf(proof);
  const kind = { number: en.task.number, link: en.task.link, picture: en.task.picture }[proof.kind];
  let shown: ReactNode;
  if (proof.kind === 'number') {
    shown = (
      <>
        <p className="ty-figure-md">{proof.value}</p>
        <p className="ty-small inbox-soft">{proof.label}</p>
        <p className="ty-small inbox-soft">{sourceOf(proof, now)}</p>
      </>
    );
  } else if (proof.kind === 'link') {
    shown = <p className="ty-ui">{proof.label}</p>;
  } else {
    // Not the picture itself: loading it would tell a stranger's server that the owner is looking.
    shown = <p className="ty-small task-picture">{proof.altText}</p>;
  }
  return (
    <div className="task-card">
      <p className="ty-small inbox-soft">{kind}</p>
      {shown}
      {address && (
        <Button variant="plain" icon="link" size="sm" href={address}>
          {en.task.openIn(new URL(address).hostname)}
        </Button>
      )}
    </div>
  );
}

function money({ cents, currency }: Task['cost']['ai']): string {
  return new Intl.NumberFormat('en-GB', { style: 'currency', currency }).format(cents / 100);
}
