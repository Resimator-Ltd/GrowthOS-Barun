import { useQuery } from '@tanstack/react-query';
import { Link, Navigate, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useRef, useState } from 'react';

import {
  agentQuery,
  type BriefTask,
  type OneAgent as Agent,
  pauseAgent,
  type PermissionLevel,
  resumeAgent,
  setPermission,
} from '../../api/agents';
import { agentModelsQuery } from '../../api/models';
import { type NotDone, useTell } from '../../api/tell';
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
import { dayName, sinceDay, timeOf } from '../../shell/when';
import {
  AgentRow,
  AgentState,
  Banner,
  Button,
  Face,
  FigureStrip,
  ListRow,
  Section,
  Skeleton,
  Tag,
  Toast,
} from '../../ui';
import './agent.css';
import { KeyMenu } from './KeyMenu';
import { MayDo } from './MayDo';
import { ModelsOf } from './ModelsOf';
import { PauseDialog } from './PauseDialog';

export function OneAgent({ id }: { id: string }) {
  const known = useQuery({ ...agentQuery(id), refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const back = useBack();
  // Its models come by themselves. Once they are there, they are as old as they are.
  const models = useQuery({ ...agentModelsQuery(id), enabled: false });
  useFocusAfterFailure(failed);

  if (data) return <Loaded agent={data} old={oldNews(known, ...(models.data ? [models] : []))} />;
  // An old link leads where every address without a page leads (F21).
  if (data === null) return <Navigate to="/overview" replace />;
  return (
    <Page title={en.agent.title} back={back} busy={!failed} ownProblem>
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
          <Skeleton rows={5} faces />
        )}
      </Section>
    </Page>
  );
}

/** To the business, as in the frame, and from an agent of no single one to the chart. */
function useBack(business: Agent['business'] = null) {
  const navigate = useNavigate();
  return {
    label: business?.name ?? en.pages.chart,
    onBack: () => {
      if (business)
        void navigate({ to: '/business/$businessId', params: { businessId: business.id } });
      else void navigate({ to: '/agents' });
    },
  };
}

/** What the owner asked for and what did not happen. It is said while it is still so. */
interface Failed extends NotDone {
  what: 'pause' | 'resume';
}

/** Without a word from the server nobody knows whether the agent works, and the page says so. */
function titleOf({ what, certain }: Failed, name: string): string {
  if (what === 'pause') return en.agent.mayStillWork(name);
  return certain ? en.agent.notStarted(name) : en.agent.mayWorkAgain(name);
}

function Loaded({ agent, old }: { agent: Agent; old: OldNews }) {
  const { id, name, role, state, pausedAt, question, stuck, task } = agent;
  const navigate = useNavigate();
  const back = useBack(agent.business);
  const now = useNow();
  const top = useRef<HTMLDivElement>(null);
  const { busy, tell } = useTell<Agent>(agentQuery(id).queryKey);
  const [asking, setAsking] = useState<'permission' | 'pause' | null>(null);
  const [failed, setFailed] = useState<Failed | null>(null);
  const [saved, setSaved] = useToast<true>();

  async function pause() {
    setFailed(null);
    const why = await tell(pauseAgent(id), (after) => after.pausedAt !== null);
    setAsking(null);
    goOnAt(top.current);
    if (why) setFailed({ ...why, what: 'pause' });
  }

  async function resume(from: string) {
    setFailed(null);
    const why = await tell(resumeAgent(id, from), (after) => after.pausedAt === null);
    goOnAt(top.current);
    if (why) setFailed({ ...why, what: 'resume' });
  }

  /** Gives why it was not saved, which the dialog says. */
  async function save(permission: PermissionLevel): Promise<NotDone | null> {
    setSaved(null);
    // Also when it is the level that the page shows: the page can be old, and the owner wants this one.
    const why = await tell(setPermission(id, permission), (after) => {
      return after.permission === permission;
    });
    if (why) return why;
    setSaved(true);
    setAsking(null);
    goOnAt(top.current);
    return null;
  }

  // An agent that is stuck stands at the task that failed.
  const at = task ?? agent.tasks.find((one) => one.id === stuck?.task) ?? null;

  const openTask = (taskId: string) => {
    void navigate({ to: '/task/$taskId', params: { taskId } });
  };
  const askPermission = () => {
    setAsking('permission');
  };
  const isPaused = pausedAt !== null;
  // Only while it is still true: the agent may have been paused or started somewhere else meanwhile.
  const stillFailed = failed !== null && isPaused === (failed.what === 'resume') ? failed : null;

  let banner: ReactNode = null;
  if (isPaused) {
    const title = en.agent.pausedAt(day(pausedAt, now), timeOf(pausedAt));
    banner = (
      <Banner
        title={title}
        tone="watch"
        action={en.agent.startAgain}
        onAction={() => {
          void resume(pausedAt);
        }}
      >
        {en.agent.startsNothing(name)}
      </Banner>
    );
  } else if (agent.businessPaused && agent.business) {
    const { business } = agent;
    banner = (
      <Banner
        title={en.agent.businessPaused(business.name)}
        tone="watch"
        action={en.agent.openBusiness(business.name)}
        onAction={() => {
          void navigate({ to: '/business/$businessId', params: { businessId: business.id } });
        }}
      >
        {en.agent.startsNothing(name)}
      </Banner>
    );
  } else if (state === 'stopped') {
    banner = (
      <Banner
        title={en.agent.allStopped}
        tone="watch"
        action={en.agent.openSettings}
        onAction={() => {
          void navigate({ to: '/settings' });
        }}
      >
        {en.agent.startsWithTeam(name)}
      </Banner>
    );
  } else if (stuck) {
    banner = (
      <Banner
        title={en.agent.stuck(name)}
        tone="act"
        action={en.agent.openTask}
        onAction={() => {
          openTask(stuck.task);
        }}
      >
        {stuck.why}
      </Banner>
    );
  }

  return (
    <Page
      old={old}
      title={en.agent.name(name, role)}
      note={en.agent.note(agent.business?.name ?? null, agent.team, sinceDay(agent.since, now))}
      back={back}
      actions={
        <>
          <Button
            variant="brand"
            icon="ask"
            onClick={() => {
              void navigate({ to: '/ask', search: { to: id } });
            }}
          >
            {en.asking.title}
          </Button>
          <KeyMenu
            label={en.agent.more(name)}
            items={[
              { label: en.agent.changePermission, icon: 'lock', onClick: askPermission },
              ...(isPaused
                ? []
                : [
                    {
                      label: en.agent.pause(name),
                      icon: 'clock',
                      onClick: () => {
                        setAsking('pause');
                      },
                    },
                  ]),
            ]}
          />
        </>
      }
    >
      <div className="go-withside agent">
        <div ref={top} tabIndex={-1} className="agent-main">
          {stillFailed && (
            <Section>
              <Banner
                title={titleOf(stillFailed, name)}
                tone="act"
                {...(stillFailed.what === 'pause' && {
                  action: en.errors.tryAgain,
                  onAction: () => {
                    void pause();
                  },
                })}
              >
                {stillFailed.text}
              </Banner>
            </Section>
          )}
          {banner && <Section>{banner}</Section>}
          {question && state !== 'paused' && state !== 'stopped' && (
            <Section title={question.question}>
              <p className="ty-ui">{question.recommendation}</p>
              <div className="agent-answer">
                <Button
                  variant="turn"
                  onClick={() => {
                    const params = { questionId: question.id };
                    void navigate({ to: '/inbox/$questionId', params });
                  }}
                >
                  {en.agent.openQuestion}
                </Button>
              </div>
            </Section>
          )}
          <Section title={en.agent.now}>
            <div className="agent-now">
              <Face name={name} size="lg" {...(agent.face && { src: agent.face })} />
              <div>
                <Stands state={state} />
                {/* Its question stands above. */}
                {(at ?? state !== 'waiting') && (
                  <p className="ty-title-sm agent-does">{at?.title ?? en.agent.nothing}</p>
                )}
                {at && (
                  <>
                    <p className="ty-small inbox-soft">
                      {en.agent.started(moment(at.startedAt, now))}
                    </p>
                    <p className="agent-link">
                      <Link className="go-link" to="/task/$taskId" params={{ taskId: at.id }}>
                        {en.agent.openTask}
                      </Link>
                    </p>
                  </>
                )}
              </div>
            </div>
          </Section>
          <Section title={en.agent.results}>
            <FigureStrip
              items={[{ label: en.agent.withProof, value: String(agent.tasksWithProof) }]}
            />
          </Section>
          <Section title={en.agent.latest}>
            {agent.tasks.length === 0 && <p className="ty-small inbox-soft">{en.agent.noTasks}</p>}
            {agent.tasks.map((one) => (
              <div key={one.id} className="agent-task">
                <ListRow
                  title={one.title}
                  note={noteOf(one, now)}
                  onClick={() => {
                    openTask(one.id);
                  }}
                />
              </div>
            ))}
          </Section>
        </div>
        <div>
          <Section title={en.agent.mayDo(name)}>
            <div className="agent-level">
              <Tag icon="lock">{en.agent.levels[agent.permission]}</Tag>
              <p className="ty-small inbox-soft">{en.agent.does[agent.permission]}</p>
            </div>
            <p className="ty-small inbox-soft agent-always">{en.agent.always}</p>
            <div className="agent-change">
              <Button size="sm" onClick={askPermission}>
                {en.agent.changePermission}
              </Button>
            </div>
          </Section>
          <ModelsOf id={id} name={name} />
          {agent.learned.length > 0 && (
            <Section title={en.agent.learned(name)}>
              {agent.learned.map(({ id, text, source }) => (
                <div key={id} className="agent-task">
                  <ListRow
                    title={text}
                    note={en.agent.learnedFrom(source)}
                    onClick={() => {
                      void navigate({ to: '/memory' });
                    }}
                  />
                </div>
              ))}
            </Section>
          )}
          {agent.checker && (
            <Section title={en.agent.worksWith}>
              <div className="agent-who">
                <Colleague {...agent.checker} />
              </div>
            </Section>
          )}
        </div>
      </div>
      {asking === 'permission' && (
        <MayDo
          name={name}
          now={agent.permission}
          busy={busy}
          onSave={save}
          onClose={() => {
            setAsking(null);
          }}
        />
      )}
      {asking === 'pause' && (
        <PauseDialog
          name={name}
          busy={busy}
          onPause={() => {
            void pause();
          }}
          onClose={() => {
            setAsking(null);
          }}
        />
      )}
      {saved && (
        <div className="inbox-toast">
          <Toast>{en.agent.saved(name)}</Toast>
        </div>
      )}
    </Page>
  );
}

/** What an agent does, in the one word or few beside its dot. */
function Stands({ state }: { state: Agent['state'] }) {
  if (state === 'working') return <AgentState state="working" />;
  if (state === 'waiting') return <AgentState state="waiting" />;
  return <AgentState state="looking">{en.agent.stands[state]}</AgentState>;
}

function Colleague({ id, name, role, face }: NonNullable<Agent['checker']>) {
  const navigate = useNavigate();
  return (
    <AgentRow
      name={name}
      role={role}
      {...(face && { face })}
      task={en.task.checks}
      onSelect={() => {
        void navigate({ to: '/agent/$agentId', params: { agentId: id } });
      }}
    />
  );
}

/** Nothing for today, because then the time says enough. */
function day(time: string, now: Date): string | null {
  const name = dayName(time, now);
  return name === en.time.today ? null : name;
}

const moment = (time: string, now: Date) => en.task.moment(day(time, now), timeOf(time));

function noteOf({ state, startedAt, finishedAt, proof }: BriefTask, now: Date): string {
  if (state === 'running') return en.agent.running(moment(startedAt, now));
  if (state === 'still') return en.agent.still(moment(startedAt, now));
  const over = dayName(finishedAt ?? startedAt, now);
  if (state === 'failed') return en.agent.failed(over);
  if (state === 'sentBack') return en.agent.sentBack;
  return proof === null ? en.agent.done(over) : `${en.agent.done(over)}. ${en.agent.proof(proof)}`;
}
