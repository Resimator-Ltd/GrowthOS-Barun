import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Navigate, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useRef, useState } from 'react';

import { NoAnswer } from '../../api/settings';
import {
  type OneTask as Task,
  sendBack,
  type TaskProof,
  taskQuery,
  tryAgain,
  undoSendBack,
} from '../../api/tasks';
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

/** The frame goes back to the business, whose page comes with step 2.15. */
function useBack() {
  const navigate = useNavigate();
  return {
    label: en.menu.overview,
    onBack: () => {
      void navigate({ to: '/overview' });
    },
  };
}

/** Something that the owner asked for and that was not done. */
interface Refused {
  title: string;
  text: string;
}

/** The words of the server when it refused, or else ours: then nobody answered. */
function reason(error: unknown): string {
  return (error instanceof NoAnswer ? error.reason : null) ?? en.task.checkConnection;
}

function Loaded({ task, old }: { task: Task; old: OldNews | null }) {
  const { agent, checker, about, state } = task;
  const queries = useQueryClient();
  const navigate = useNavigate();
  const back = useBack();
  const now = useNow();
  const top = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [refused, setRefused] = useState<Refused | null>(null);
  const [toast, setToast] = useToast<'sent' | 'undone'>();

  /** Only what the server says is shown. After a refusal the page asks how things are now. */
  async function change(asked: Promise<Task>): Promise<unknown> {
    setBusy(true);
    setRefused(null);
    setToast(null);
    const { queryKey } = taskQuery(task.id);
    try {
      const changed = await asked;
      await queries.cancelQueries({ queryKey });
      queries.setQueryData(queryKey, changed);
      return null;
    } catch (error) {
      void queries.invalidateQueries({ queryKey });
      return error;
    } finally {
      setBusy(false);
    }
  }

  async function onSend(text: string): Promise<string | null> {
    const error = await change(sendBack(task, text));
    // What was written stays in the dialog when nobody answered.
    if (error && !(error instanceof NoAnswer && error.reason)) return en.task.notSent;
    setAsking(false);
    goOnAt(top.current);
    if (error) setRefused({ title: en.task.notSentBack, text: reason(error) });
    else setToast('sent');
    return null;
  }

  async function onUndo() {
    goOnAt(top.current);
    const error = await change(undoSendBack(task));
    if (!error) setToast('undone');
    else {
      const late = error instanceof NoAnswer && error.reason;
      const title = late ? en.task.undoTooLate : en.task.notUndone;
      setRefused({ title, text: reason(error) });
    }
  }

  async function onTryAgain() {
    const error = await change(tryAgain(task));
    if (error) setRefused({ title: en.task.notStarted(agent.name), text: reason(error) });
    else goOnAt(null);
  }

  const { sentBack } = task;
  // It is said until the work is done, so also while the agent works on it again.
  const returned = state === 'done' || state === 'failed' ? null : sentBack;
  const by = returned?.byOwner ? en.task.you : checker.name;
  const canUndo =
    sentBack?.undoUntil != null && new Date(sentBack.undoUntil) > now && state === 'sentBack';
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
      note={en.task.note(agent.name, agent.role, about, where(task, returned, by, now))}
      back={back}
      actions={actions}
    >
      <div className="go-withside">
        <div ref={top} tabIndex={-1} className="task-main">
          {refused && (
            <Section>
              <Banner title={refused.title} tone="act">
                {refused.text}
              </Banner>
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
                action={en.overview.openInbox}
                onAction={() => {
                  void navigate({ to: '/inbox' });
                }}
              />
            </Section>
          )}
          {returned && (
            <Section>
              <Banner title={en.task.sentThisBack(by)} tone="watch">
                {en.task.quoted(returned.text)}{' '}
                {state === 'sentBack' ? en.task.startsSoon(agent.name) : en.task.again(agent.name)}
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
              <p className="ty-small inbox-soft">{soFar(task.proof)}</p>
            </Section>
          )}
        </div>
        <div>
          <Section title={en.task.why}>
            <p className="ty-ui">{task.why}</p>
          </Section>
          <Section title={en.task.who}>
            <div className="task-who">
              <AgentRow {...named(agent)} task={en.task.did} />
              <AgentRow {...named(checker)} task={en.task.checks} />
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
      {toast && (
        <div className="inbox-toast">
          <Toast
            {...(toast === 'sent' &&
              canUndo &&
              !busy && {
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

const named = ({ name, role, face }: Task['agent']) => ({ name, role, ...(face && { face }) });

/** Where the task is and since when. */
function where(task: Task, returned: Task['sentBack'], by: string, now: Date): string {
  const moment = (time: string) => {
    const day = dayName(time, now);
    return en.task.moment(day === en.time.today ? null : day, timeOf(time));
  };
  const { state, startedAt, finishedAt } = task;
  if (state === 'waiting') return en.task.needsAnswer;
  if (returned) return en.task.sentBackBy(by, moment(returned.at));
  if (state === 'running') return en.task.runningSince(moment(startedAt));
  const over = finishedAt ?? startedAt;
  const at = [dayName(over, now), timeOf(over)] as const;
  return state === 'failed' ? en.task.failedAt(...at) : en.task.doneAt(...at);
}

/** The proof there is before the work is done. Only what the server knows the source of. */
function soFar(proof: TaskProof[]): string {
  const numbers = proof.flatMap((one) =>
    one.kind === 'number' ? [`${one.value} ${one.label}`] : [],
  );
  const last = numbers.at(-1);
  return last === undefined ? en.task.proofLater : `${en.task.proofLater} ${en.task.soFar(last)}`;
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
    const day = dayName(proof.updatedAt, now);
    const from = day === en.time.today ? null : day;
    shown = (
      <>
        <p className="ty-figure-md">{proof.value}</p>
        <p className="ty-small inbox-soft">{proof.label}</p>
        <p className="ty-small inbox-soft">
          {en.question.proofFrom(proof.source, from, timeOf(proof.updatedAt))}
        </p>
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
