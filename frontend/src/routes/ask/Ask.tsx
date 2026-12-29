import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Navigate, useNavigate } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';

import {
  askAgent,
  type AskPage,
  askQuery,
  type CanAnswer,
  makeTask,
  type Talk,
  talkQuery,
} from '../../api/asking';
import { useChanges } from '../../api/changes';
import { NoAnswer } from '../../api/settings';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { goOnAt, oldNews, useFocusAfterFailure, useNow, useToast } from '../../shell/page-parts';
import { dayName, timeOf } from '../../shell/when';
import {
  AgentState,
  AskBar,
  Banner,
  Button,
  EmptyState,
  ListRow,
  Section,
  Select,
  Skeleton,
  Toast,
} from '../../ui';
import './ask.css';
import { After, Lines, Lost, type NotSent, useField, withQuestion } from './talk';
import { Written } from './Written';

/** Whoever knows best. The Chief finds out who that is. */
const BEST = 'best';

interface NotSentHere extends NotSent {
  /** The answer that it asks more about. */
  after: string | null;
  /** Who was asked, and nothing for whoever knows best. */
  to: string | null;
}

/** The owner asks an agent, and sees what it does to find out (R3-Ask). */
export function Ask({ to, talk: id }: { to: string | null; talk: string | null }) {
  const page = useQuery({ ...askQuery, refetchInterval: ASK_EVERY });
  const talk = useQuery({
    ...talkQuery(id ?? ''),
    enabled: id !== null,
    refetchInterval: ASK_EVERY,
  });
  const queries = useQueryClient();
  const navigate = useNavigate();
  const now = useNow();
  const bar = useRef<HTMLDivElement>(null);
  const [notSent, setNotSent] = useState<NotSentHere | null>(null);
  const [onItsWay, setOnItsWay] = useState<{ text: string; after: string | null } | null>(null);
  /** The answer that is turned into a task, until the server has said that somebody writes it. */
  const [making, setMaking] = useState<string | null>(null);
  const [notMade, setNotMade] = useState<{ from: string; certain: boolean } | null>(null);
  const [toast, setToast] = useToast<string>();
  const changes = useChanges();
  const isBusy = onItsWay !== null || making !== null;
  /** The talk that is open, and nothing after the owner left the page. */
  const here = useRef<string | null | undefined>(undefined);
  useEffect(() => {
    here.current = id;
    return () => {
      here.current = undefined;
    };
  }, [id]);
  const parts = id === null ? [page] : [page, talk];
  const failed = parts.some((one) => one.data === undefined && one.errorUpdateCount > 0);
  useFocusAfterFailure(failed);

  useField(bar, isBusy);

  // The owner waited for it here, so it is told when it comes.
  const written = talk.data?.task ?? null;
  const wrote = useRef<string | null>(null);
  useEffect(() => {
    if (written?.state === 'asked' && wrote.current === id) setToast(id);
    wrote.current = written?.state === 'writing' ? id : null;
  }, [id, written?.state, setToast]);

  // An old link leads to an empty page.
  if (id !== null && talk.data === null) return <Navigate to="/ask" replace />;
  if (page.data === undefined || (id !== null && !talk.data)) {
    return (
      <Page title={en.asking.title} busy={!failed} ownProblem>
        <Section>
          {failed ? (
            <Banner
              title={en.errors.connectionLost}
              tone="offline"
              action={en.errors.tryAgain}
              onAction={() => {
                for (const one of parts) void one.refetch();
              }}
            />
          ) : (
            <Skeleton rows={4} faces />
          )}
        </Section>
      </Page>
    );
  }

  const known = id === null ? null : (talk.data ?? null);
  const shown = onItsWay?.after === id ? withQuestion(known, onItsWay.text, now) : known;
  const who = whoAnswers(page.data, to ?? known?.to ?? BEST);

  const chosen = who.agent !== null && who.value !== BEST ? who.agent.id : null;
  async function send(text: string, after = id, to = chosen) {
    if (isBusy) return;
    setNotSent(null);
    setOnItsWay({ text, after });
    const from = here.current;
    try {
      const asked = await askAgent({
        text,
        to,
        after,
      });
      queries.setQueryData(talkQuery(asked.id).queryKey, asked);
      void queries.invalidateQueries(askQuery);
      // The owner can be somewhere else by now, and finds it under "Asked lately".
      if (here.current === from) {
        void navigate({ to: '/ask', search: { to: to ?? BEST, talk: asked.id } });
      }
    } catch (error) {
      if (!(error instanceof NoAnswer)) throw error;
      setNotSent({ text, after, to, certain: error.failure !== 'no-answer' });
      // It may have arrived all the same, and then it stands there.
      void queries.invalidateQueries(askQuery);
    } finally {
      setOnItsWay(null);
    }
  }

  async function turnIntoTask(from: string) {
    if (isBusy) return;
    goOnAt(null);
    setNotMade(null);
    setMaking(from);
    const before = here.current;
    try {
      const talk = await makeTask(from);
      queries.setQueryData(talkQuery(talk.id).queryKey, talk);
      if (here.current === before) goTo(talk.id);
    } catch (error) {
      if (!(error instanceof NoAnswer)) throw error;
      // Asked again, the server goes on with the one that there is.
      setNotMade({ from, certain: error.failure !== 'no-answer' });
    } finally {
      setMaking(null);
    }
  }

  /** To another part of the same talk. */
  const goTo = (talkId: string) => {
    void navigate({ to: '/ask', search: { ...(to !== null && { to }), talk: talkId } });
  };

  /** The task does not start, and the answer is there again. */
  async function undoTask({ id: written, task }: Talk) {
    if (!task || task.question === null) return;
    goOnAt(null);
    setToast(null);
    const isLeft = await changes.answer(task.question, 'no');
    // It may have arrived all the same, or somebody answered before.
    void queries.invalidateQueries(talkQuery(written));
    if (!isLeft) return;
    if (here.current === written) goTo(task.from);
  }

  const open = (talkId?: string) => {
    setNotSent(null);
    setNotMade(null);
    void navigate({ to: '/ask', search: talkId === undefined ? {} : { talk: talkId } });
  };

  const task = shown?.task ?? null;
  // Where nothing came of a task, its answer can be turned into another one.
  const answer = task?.from ?? id;
  const isAnswer = shown?.state === 'answered' || shown?.state === 'unknown';
  const actions =
    isAnswer && answer !== null ? (
      <>
        <Button variant="quiet" disabled={isBusy} onClick={() => void turnIntoTask(answer)}>
          {en.asking.makeTask}
        </Button>
        {shown.state === 'unknown' ? (
          <Button
            variant="quiet"
            onClick={() => {
              goOnAt(null);
              open();
            }}
          >
            {en.asking.leaveIt}
          </Button>
        ) : (
          <Button
            variant="quiet"
            onClick={() => {
              goOnAt(bar.current?.querySelector('input'));
            }}
          >
            {en.asking.askMore}
          </Button>
        )}
      </>
    ) : null;
  const isMaking = making !== null && making === answer;

  return (
    <Page
      old={oldNews(...parts)}
      title={en.asking.title}
      {...(who.note !== null && { note: who.note })}
      {...(shown && {
        back: {
          label: en.asking.title,
          onBack: () => {
            open();
          },
        },
      })}
      actions={
        who.agent && (
          <Select
            label={en.asking.who}
            options={who.options}
            value={who.value}
            onChange={(value) => {
              const search = { to: value, ...(id !== null && { talk: id }) };
              void navigate({ to: '/ask', search, replace: true });
            }}
          />
        )
      }
    >
      <div className="go-withside ask">
        <div className="ask-main">
          <div className="go-section ask-talk">
            {shown ? (
              <Lines talk={shown} />
            ) : (
              <EmptyState title={who.agent ? en.asking.anything : en.asking.nobody} icon="ask">
                {who.agent ? en.asking.anythingText : en.asking.nobodyText}
              </EmptyState>
            )}
          </div>
          {shown && (
            <After
              talk={shown}
              now={now}
              onAgain={(text) => {
                if (task) {
                  void turnIntoTask(task.from);
                  return;
                }
                goOnAt(null);
                void send(text);
              }}
              {...(actions &&
                task === null &&
                !isMaking && { actions: <div className="ask-actions">{actions}</div> })}
            />
          )}
          {isMaking && (
            <Section>
              <AgentState state="looking">{en.asking.writing}</AgentState>
            </Section>
          )}
          {shown && task && !isMaking && (
            <Written task={task} onUndo={() => void undoTask(shown)} actions={actions} />
          )}
          {notMade?.from === answer && (
            <Section>
              <Banner
                title={notMade.certain ? en.asking.noTask : en.asking.maybeNoTask}
                tone="act"
                action={en.errors.tryAgain}
                onAction={() => void turnIntoTask(notMade.from)}
              >
                {notMade.certain ? en.errors.tryLater : en.errors.checkConnection}
              </Banner>
            </Section>
          )}
          {notSent && (
            <Lost
              notSent={notSent}
              onAgain={() => {
                goOnAt(bar.current?.querySelector('input'));
                void send(notSent.text, notSent.after, notSent.to);
              }}
            />
          )}
          {who.agent && (
            <div ref={bar} className="go-section">
              <AskBar
                mode="ask"
                placeholder={who.placeholder}
                suggestions={shown?.state === 'answered' ? [en.asking.wouldYouDo] : []}
                onSend={(_, text) => {
                  // A suggestion goes when it is pressed.
                  goOnAt(bar.current?.querySelector('input'));
                  void send(text);
                }}
              />
            </div>
          )}
        </div>
        <div>
          {page.data.lately.length > 0 && (
            <Section title={en.asking.lately}>
              {page.data.lately.map(({ id: one, question, askedAt }) => (
                <div key={one} className="ask-row">
                  <ListRow
                    title={question}
                    note={asked(askedAt, now)}
                    onClick={() => {
                      open(one);
                    }}
                  />
                </div>
              ))}
            </Section>
          )}
        </div>
      </div>
      {shown && task?.state === 'asked' && toast === shown.id && (
        <div className="inbox-toast">
          <Toast action={en.inbox.undo} onAction={() => void undoTask(shown)}>
            {en.asking.taskWaits(task.who?.name ?? null)}
          </Toast>
        </div>
      )}
    </Page>
  );
}

/** Who can be chosen, and who is. */
function whoAnswers({ chief, others }: AskPage, wanted: string) {
  const name = ({ name, role, about }: CanAnswer) => en.asking.agent(name, role, about);
  const everybody = [...(chief ? [chief] : []), ...others];
  const options = [
    ...(chief ? [{ value: BEST, label: en.asking.best }] : []),
    ...everybody.map((agent) => ({ value: agent.id, label: name(agent) })),
  ];
  const chosen = everybody.find(({ id }) => id === wanted);
  // An agent can be gone, and without a Chief nobody knows who knows best.
  const agent = chosen ?? everybody[0] ?? null;
  const isBest = chosen === undefined && chief !== null;
  let note: string | null = null;
  if (agent) {
    note = isBest
      ? en.asking.bestAnswers(agent.name, agent.role)
      : en.asking.answers(agent.name, agent.role);
  }
  const placeholder =
    agent === null || agent === chief ? en.asking.askChief : en.asking.ask(agent.name);
  return { options, agent, note, placeholder, value: isBest ? BEST : (agent?.id ?? BEST) };
}

/** "Today, 08:50", as the frame has it, or the day alone. */
function asked(time: string, now: Date): string {
  const day = dayName(time, now);
  const name = `${day.charAt(0).toUpperCase()}${day.slice(1)}`;
  return day === en.time.today ? `${name}, ${timeOf(time)}` : name;
}
