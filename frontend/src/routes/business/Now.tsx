import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { type ReactNode, type RefObject, useRef, useState } from 'react';

import { askAgent, askQuery, talkQuery } from '../../api/asking';
import {
  type BusinessPlan,
  pauseBusiness,
  planQuery,
  resumeBusiness,
  setFocus,
  undoFocus,
} from '../../api/business';
import { inboxQuery } from '../../api/inbox';
import type { Inbox } from '../../api/questions';
import { NoAnswer } from '../../api/settings';
import { type NotDone, useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { goOnAt, useNow, useToast } from '../../shell/page-parts';
import { dayName, timeOf } from '../../shell/when';
import { AgentRow, AskBar, Banner, Button, Question, Section, Skeleton, Toast } from '../../ui';
import { Lost, type NotSent, useField } from '../ask/talk';
import { NotUndone } from '../inbox/NotUndone';
import { AnswerHere, Done, Refused, useAnswering } from '../question/AnswerHere';
import { PauseBusiness } from './PauseBusiness';

/** It goes with every step of every agent of the business. The server refuses what is longer. */
const LONGEST_FOCUS = 500;

type Member = BusinessPlan['now']['team'][number];

/** What the owner asked for and what did not happen. It is said while it is still so. */
interface Failed extends NotDone {
  what: 'pause' | 'resume';
}

/** Without a word from the server nobody knows whether the agents work, and the page says so. */
function titleOf({ what, certain }: Failed, name: string): string {
  if (what === 'pause') return en.agent.mayStillWork(name);
  return certain ? en.agent.notStarted(name) : en.agent.mayWorkAgain(name);
}

/** The tab "Now" of a business (R2-Biz-Now-Plain). */
export function Now({ plan }: { plan: BusinessPlan }) {
  const { id, name, agents, now } = plan;
  const { line, decision, focus, team, pausedAt } = now;
  const { busy, tell } = useTell<BusinessPlan>(planQuery(id).queryKey);
  const side = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState(false);
  const [failed, setFailed] = useState<Failed | null>(null);
  const [notSet, setNotSet] = useState<NotSent | null>(null);
  const [notUndone, setNotUndone] = useState<(NotDone & { focus: string }) | null>(null);
  const [focusSaid, setFocusSaid] = useToast<string>();
  const time = useNow();
  const [lead] = team;

  async function pause() {
    setFailed(null);
    const why = await tell(pauseBusiness(id), (after) => after.paused);
    setAsking(false);
    goOnAt(side.current);
    if (why) setFailed({ ...why, what: 'pause' });
  }
  async function resume(from: string) {
    setFailed(null);
    const why = await tell(resumeBusiness(id, from), (after) => !after.paused);
    goOnAt(side.current);
    if (why) setFailed({ ...why, what: 'resume' });
  }

  /** The words of a focus that was not set stay, so that they can be sent again. */
  async function putFirst(text: string) {
    if (busy) return;
    setNotSet(null);
    setNotUndone(null);
    setFocusSaid(null);
    const why = await tell(setFocus(id, text), (after) => after.now.focus?.text === text);
    if (why) setNotSet({ text, certain: why.certain });
    else setFocusSaid(text);
  }
  async function takeBack(from: string) {
    goOnAt(side.current);
    setFocusSaid(null);
    setNotUndone(null);
    const why = await tell(undoFocus(id, from), (after) => after.now.focus?.id !== from);
    if (why) setNotUndone({ ...why, focus: from });
  }

  const canUndo = focus !== null && new Date(focus.undoUntil) > time;
  // Only while it is still true: it may have been paused or started somewhere else meanwhile.
  const stillFailed = failed !== null && plan.paused === (failed.what === 'resume') ? failed : null;
  return (
    <div className="go-withside business-now">
      <div>
        {[line, decision, focus].some((one) => one !== null) && (
          <Section>
            <div className="business-says">
              {line !== null && <p className="ty-ui">{line}</p>}
              {focus && (
                <div>
                  <p className="ty-small inbox-soft">{en.business.focus}</p>
                  <p className="ty-ui">{focus.text}</p>
                </div>
              )}
              {decision && (
                <div>
                  <p className="ty-small inbox-soft">{en.business.lastDecision}</p>
                  <p className="ty-ui">{en.inbox.sentence(decision.text)}</p>
                </div>
              )}
            </div>
          </Section>
        )}
        <Team plan={plan} />
        {notSet && (
          <Lost
            notSent={notSet}
            titles={[en.business.focusNotSet, en.business.focusMaybeNotSet]}
            onAgain={() => {
              void putFirst(notSet.text);
            }}
          />
        )}
        {lead && (
          <Ask
            to={lead.id}
            settingFocus={busy}
            onFocus={(text) => {
              void putFirst(text);
            }}
          />
        )}
        {!plan.paused && (
          <Section>
            <Button
              onClick={() => {
                setAsking(true);
              }}
            >
              {en.business.pause}
            </Button>
          </Section>
        )}
      </div>
      <div ref={side} role="group" aria-label={en.business.needsYou} tabIndex={-1}>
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
        {notUndone && focus?.id === notUndone.focus && (
          <Section>
            <Banner
              title={
                notUndone.certain ? en.business.focusNotUndone : en.business.focusMaybeNotUndone
              }
              tone="act"
              {...(canUndo && {
                action: en.errors.tryAgain,
                onAction: () => {
                  void takeBack(focus.id);
                },
              })}
            >
              {notUndone.text}
            </Banner>
          </Section>
        )}
        {canUndo && (
          <Section>
            <Question
              answered={en.business.newFocus(focus.text)}
              onUndo={() => {
                void takeBack(focus.id);
              }}
            />
          </Section>
        )}
        {pausedAt === null ? (
          <Questions business={id} side={side} />
        ) : (
          <Paused
            since={pausedAt}
            onStart={() => {
              void resume(pausedAt);
            }}
          />
        )}
      </div>
      {canUndo && focusSaid === focus.text && (
        <div className="inbox-toast">
          <Toast
            action={en.inbox.undo}
            onAction={() => {
              void takeBack(focus.id);
            }}
          >
            {en.business.focusSet(name)}
          </Toast>
        </div>
      )}
      {asking && (
        <PauseBusiness
          name={name}
          agents={agents}
          busy={busy}
          onPause={() => {
            void pause();
          }}
          onClose={() => {
            setAsking(false);
          }}
        />
      )}
    </div>
  );
}

function Paused({ since, onStart }: { since: string; onStart: () => void }) {
  const day = dayName(since, useNow());
  return (
    <Section>
      <Banner
        title={en.agent.pausedAt(day === en.time.today ? null : day, timeOf(since))}
        tone="watch"
        action={en.agent.startAgain}
        onAction={onStart}
      >
        {en.business.startsNothing}
      </Banner>
    </Section>
  );
}

/** Who is here, and at what. Nobody who stands still is called working (R-09). */
function Team({ plan }: { plan: BusinessPlan }) {
  const { team } = plan.now;
  const { paused, agents, working } = plan;
  const navigate = useNavigate();
  return (
    <Part label={en.business.team}>
      <div className="business-count">
        <p className="ty-figure-lg">{agents}</p>
        <p className="ty-ui-strong">{en.business.agents(agents)}</p>
      </div>
      <p className="ty-small inbox-soft">
        {paused ? en.business.allPaused(working) : en.business.standing(countOf(team))}
      </p>
      <div className="business-members">
        {team.map(({ id, name, role, face, state, task }) => (
          <AgentRow
            key={id}
            name={name}
            role={role}
            {...(face && { face })}
            {...(state === 'waiting' && { state })}
            task={doing(state, task)}
            onSelect={() => {
              void navigate({ to: '/agent/$agentId', params: { agentId: id } });
            }}
          />
        ))}
      </div>
    </Part>
  );
}

function countOf(team: Member[]): Record<Member['state'], number> {
  const count = { working: 0, waiting: 0, stuck: 0, paused: 0, stopped: 0, idle: 0 };
  for (const { state } of team) count[state] += 1;
  return count;
}

function doing(state: Member['state'], task: string | null): string {
  if (state === 'idle') return en.agent.nothing;
  if (state === 'working' || state === 'waiting') return task ?? '';
  return en.business.stands(en.agent.stands[state], task);
}

/** A question to whoever leads the business, or what all of it puts first. */
function Ask(props: { to: string; settingFocus: boolean; onFocus: (text: string) => void }) {
  const { to, settingFocus, onFocus } = props;
  const queries = useQueryClient();
  const navigate = useNavigate();
  const bar = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState('ask');
  const [notSent, setNotSent] = useState<NotSent | null>(null);
  const isBusy = busy || settingFocus;
  useField(bar, isBusy, mode === 'focus' ? LONGEST_FOCUS : undefined);

  async function send(text: string) {
    if (isBusy) return;
    setBusy(true);
    setNotSent(null);
    try {
      const asked = await askAgent({ text, to, after: null });
      queries.setQueryData(talkQuery(asked.id).queryKey, asked);
      void queries.invalidateQueries(askQuery);
      // Whoever went on to another page finds it under "Asked lately".
      if (bar.current) void navigate({ to: '/ask', search: { to, talk: asked.id } });
    } catch (error) {
      if (!(error instanceof NoAnswer)) throw error;
      setNotSent({ text, certain: error.failure !== 'no-answer' });
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      {notSent && (
        <Lost
          notSent={notSent}
          onAgain={() => {
            void send(notSent.text);
          }}
        />
      )}
      <Section>
        <div ref={bar} className="business-ask">
          <AskBar
            onMode={setMode}
            onSend={(what, text) => {
              if (what === 'focus') onFocus(text);
              else void send(text);
            }}
          />
        </div>
      </Section>
    </>
  );
}

/** What waits for the owner in this business. It is answered here, as on Overview. */
function Questions(props: { business: string; side: RefObject<HTMLDivElement | null> }) {
  const { business, side } = props;
  const { data } = useQuery(inboxQuery);
  // That it did not come stands above the tabs.
  if (!data) {
    return (
      <Section>
        <Skeleton rows={2} faces />
      </Section>
    );
  }
  const isHere = ({ about }: { about: { business: string | null } }) => about.business === business;
  const inbox = {
    ...data,
    open: data.open.filter(isHere),
    answeredToday: data.answeredToday.filter(isHere),
  };
  return <Waiting inbox={inbox} side={side} />;
}

function Waiting(props: { inbox: Inbox; side: RefObject<HTMLDivElement | null> }) {
  const { inbox, side } = props;
  const { answer, undo, refused, done, next } = useAnswering(inbox, side);
  return (
    <>
      {refused && <Refused change={refused} />}
      <NotUndone inbox={inbox} now={useNow()} onUndo={undo} />
      <Part label={en.overview.waiting}>
        {next ? (
          <AnswerHere question={next} onAnswer={answer} />
        ) : (
          <p className="ty-small inbox-soft">{en.map.nothingWaits}</p>
        )}
      </Part>
      {done && <Done answered={done} onUndo={undo} />}
    </>
  );
}

/** A part whose name is not drawn, and is read aloud. */
function Part({ label, children }: { label: string; children: ReactNode }) {
  return (
    <section className="go-section" aria-label={label}>
      <h2 className="inbox-unseen">{label}</h2>
      {children}
    </section>
  );
}
