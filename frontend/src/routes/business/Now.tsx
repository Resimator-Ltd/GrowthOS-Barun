import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { type ReactNode, type RefObject, useRef, useState } from 'react';
import { flushSync } from 'react-dom';

import { askAgent, askQuery, talkQuery } from '../../api/asking';
import { type BusinessPlan, pauseBusiness, planQuery, resumeBusiness } from '../../api/business';
import { inboxQuery } from '../../api/inbox';
import type { Inbox } from '../../api/questions';
import { NoAnswer } from '../../api/settings';
import { type NotDone, useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { goOnAt, useNow } from '../../shell/page-parts';
import { dayName, timeOf } from '../../shell/when';
import { AgentRow, AskBar, Banner, Button, Section, Skeleton } from '../../ui';
import { Lost, type NotSent, useField } from '../ask/talk';
import { NotUndone } from '../inbox/NotUndone';
import { AnswerHere, Done, Refused, useAnswering } from '../question/AnswerHere';
import { FocusLost, NewFocus, type useFocus } from './Focus';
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

interface Fields {
  asking: ReturnType<typeof useAskLead>;
  setting: ReturnType<typeof useFocus>;
}

/** The tab "Now" of a business (R2-Biz-Now-Plain). */
export function Now({ plan, ...fields }: Fields & { plan: BusinessPlan }) {
  const { id, name, agents, now } = plan;
  const { line, decision, focus, team, pausedAt } = now;
  const { busy, tell } = useTell<BusinessPlan>(planQuery(id).queryKey);
  const side = useRef<HTMLDivElement>(null);
  const [asking, setAsking] = useState(false);
  const [failed, setFailed] = useState<Failed | null>(null);
  const [lead] = team;

  async function pause() {
    setFailed(null);
    const why = await tell(pauseBusiness(id), (after) => after.paused);
    // The dialog gives the keyboard back to its button first, which can be gone.
    flushSync(() => {
      setAsking(false);
      if (why) setFailed({ ...why, what: 'pause' });
    });
    goOnAt(side.current);
  }
  async function resume(from: string) {
    setFailed(null);
    const why = await tell(resumeBusiness(id, from), (after) => !after.paused);
    goOnAt(side.current);
    if (why) setFailed({ ...why, what: 'resume' });
  }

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
        {lead && <Ask to={lead.id} focus={focus?.text ?? null} {...fields} />}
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
        <NewFocus plan={plan} setting={fields.setting} side={side} />
        {pausedAt !== null && (
          <Paused
            since={pausedAt}
            onStart={() => {
              void resume(pausedAt);
            }}
          />
        )}
        <Questions business={id} side={side} paused={pausedAt !== null} />
      </div>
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

/** Asks whoever leads a business. It lives as long as the page of the business, so that a question that was not
 * sent is still there after a look at another tab. */
export function useAskLead() {
  const queries = useQueryClient();
  const navigate = useNavigate();
  const bar = useRef<HTMLDivElement>(null);
  const [busy, setBusy] = useState(false);
  const [lost, setLost] = useState<(NotSent & { to: string })[]>([]);

  async function send(to: string, text: string) {
    if (busy) return;
    setBusy(true);
    try {
      const asked = await askAgent({ text, to, after: null });
      queries.setQueryData(talkQuery(asked.id).queryKey, asked);
      void queries.invalidateQueries(askQuery);
      // Whoever went on to another page finds it under "Asked lately".
      if (bar.current) void navigate({ to: '/ask', search: { to, talk: asked.id } });
    } catch (error) {
      if (!(error instanceof NoAnswer)) throw error;
      const certain = error.failure !== 'no-answer';
      setLost((before) => [...before, { text, to, certain }]);
    } finally {
      setBusy(false);
    }
  }
  return {
    bar,
    busy,
    lost,
    send: (to: string, text: string) => {
      void send(to, text);
    },
    again: (one: NotSent & { to: string }) => {
      if (busy) return;
      setLost((before) => before.filter((other) => other !== one));
      // The button goes with its notice.
      bar.current?.querySelector('input')?.focus();
      void send(one.to, one.text);
    },
  };
}

/** A question to whoever leads the business, or what all of it puts first. */
function Ask({ to, focus, asking, setting }: Fields & { to: string; focus: string | null }) {
  const { bar, busy, lost, send, again } = asking;
  const [mode, setMode] = useState('ask');
  useField(bar, busy || setting.busy, mode === 'focus' ? LONGEST_FOCUS : undefined);
  return (
    <>
      {lost.map((one, place) => (
        <Lost
          key={place}
          notSent={one}
          onAgain={() => {
            again(one);
          }}
        />
      ))}
      <FocusLost setting={setting} field={bar} focus={focus} />
      <Section>
        <div ref={bar} className="business-ask">
          <AskBar
            onMode={setMode}
            onSend={(what, text) => {
              if (what === 'focus') setting.put(text);
              else send(to, text);
            }}
          />
        </div>
      </Section>
    </>
  );
}

interface Side {
  side: RefObject<HTMLDivElement | null>;
  /** Then a question waits in the inbox. What became of an answer is said all the same. */
  paused: boolean;
}

/** What waits for the owner in this business. It is answered here, as on Overview. */
function Questions(props: Side & { business: string }) {
  const { business, side, paused } = props;
  const { data } = useQuery(inboxQuery);
  // That it did not come stands above the tabs.
  if (!data) {
    if (paused) return null;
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
  return <Waiting inbox={inbox} side={side} paused={paused} />;
}

function Waiting({ inbox, side, paused }: Side & { inbox: Inbox }) {
  const { answer, undo, refused, done, next, unfinished } = useAnswering(inbox, side);
  return (
    <>
      {refused && <Refused change={refused} />}
      <NotUndone inbox={inbox} now={useNow()} onUndo={undo} />
      {(!paused || unfinished) && (
        <Part label={en.overview.waiting}>
          {next ? (
            <AnswerHere question={next} onAnswer={answer} />
          ) : (
            <p className="ty-small inbox-soft">{en.map.nothingWaits}</p>
          )}
        </Part>
      )}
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
