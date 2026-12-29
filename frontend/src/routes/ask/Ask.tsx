import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Navigate, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef, useState } from 'react';

import {
  type AnswerSource,
  askAgent,
  type AskPage,
  askQuery,
  type CanAnswer,
  type Talk as Talked,
  type TalkLine,
  talkQuery,
} from '../../api/asking';
import { NoAnswer } from '../../api/settings';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { goOnAt, oldNews, useFocusAfterFailure, useNow } from '../../shell/page-parts';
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
  Talk,
} from '../../ui';
import { LONGEST } from '../task/SendBack';
import './ask.css';

/** Whoever knows best. The Chief finds out who that is. */
const BEST = 'best';

/** A question that did not reach the server, or perhaps did. */
interface NotSent {
  text: string;
  /** The answer that it asks more about. */
  after: string | null;
  /** Who was asked, and nothing for whoever knows best. */
  to: string | null;
  /** Whether the server said no. Otherwise nobody knows. */
  certain: boolean;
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
  const [notSent, setNotSent] = useState<NotSent | null>(null);
  const [onItsWay, setOnItsWay] = useState<{ text: string; after: string | null } | null>(null);
  const isBusy = onItsWay !== null;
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

  // The field of the design system takes no limit, and the server refuses what is longer. One question goes
  // at a time, and nothing that is typed meanwhile is lost. Each talk that opens has a new field.
  useEffect(() => {
    const field = bar.current?.querySelector('input');
    if (!field) return;
    field.maxLength = LONGEST;
    field.readOnly = isBusy;
  });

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

  const open = (talkId?: string) => {
    setNotSent(null);
    void navigate({ to: '/ask', search: talkId === undefined ? {} : { talk: talkId } });
  };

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
          {shown && <After talk={shown} now={now} onAgain={(text) => void send(text)} />}
          {notSent && (
            <Section>
              <Banner
                title={notSent.certain ? en.asking.notSent : en.asking.maybeNotSent}
                tone="act"
                action={en.errors.tryAgain}
                onAction={() => {
                  goOnAt(bar.current?.querySelector('input'));
                  void send(notSent.text, notSent.after, notSent.to);
                }}
              >
                <p>{notSent.text}</p>
                <p>{notSent.certain ? en.errors.tryLater : en.errors.checkConnection}</p>
              </Banner>
            </Section>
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
    </Page>
  );
}

/** The talk with a question that the server has not taken yet. */
function withQuestion(talk: Talked | null, text: string, now: Date): Talked {
  const line = { who: null, kind: 'question', text, at: now.toISOString() } as const;
  const { lines, ...rest } = talk ?? { id: '', to: null, lines: [], sources: [] };
  return { ...rest, state: 'looking', lines: [...lines, line] };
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

/** What was said. An agent that still looks has three moving dots behind each step. */
function Lines({ talk: { lines, state } }: { talk: Talked }) {
  const last = lines.at(-1);
  // Why there is no answer stands under the talk, and nobody said it.
  const said = lines.filter(({ kind }) => kind !== 'failure');
  return (
    <>
      <Talk
        lines={said.map((line) => {
          if (line.kind === 'question') return { you: true, text: line.text };
          return {
            ...(line.who && {
              name: line.who.name,
              role: line.who.role,
              ...(line.who.face && { face: line.who.face }),
            }),
            text: line.text,
            time: timeOf(line.at),
            step: line.kind === 'step' && isOpen(lines, line),
          };
        })}
      />
      {state === 'looking' && last?.kind === 'question' && (
        <div className="ask-looking">
          <AgentState state="looking">{en.asking.looking}</AgentState>
        </div>
      )}
    </>
  );
}

/** Whether nobody has answered yet what this step is for. */
function isOpen(lines: TalkLine[], step: TalkLine): boolean {
  const after = lines.slice(lines.indexOf(step) + 1);
  const next = after.find(({ kind }) => kind !== 'step');
  return next === undefined || next.kind === 'question';
}

/** What stands under a talk: where it comes from, or why there is no answer. */
function After(props: { talk: Talked; now: Date; onAgain: (text: string) => void }) {
  const { talk, now, onAgain } = props;
  const { state, lines, sources } = talk;
  let banner: ReactNode = null;
  if (state === 'unknown') {
    banner = (
      <Banner title={en.asking.guessFree} tone="info" icon="info">
        {en.asking.guessFreeText}
      </Banner>
    );
  } else if (state === 'failed') {
    const question = lines.findLast(({ kind }) => kind === 'question');
    banner = (
      <Banner
        title={en.asking.noAnswer}
        tone="act"
        {...(question && {
          action: en.errors.tryAgain,
          onAction: () => {
            goOnAt(null);
            onAgain(question.text);
          },
        })}
      >
        {lines.at(-1)?.text}
      </Banner>
    );
  }
  return (
    <>
      {banner && <Section>{banner}</Section>}
      {sources.length > 0 && (
        <Section title={en.asking.from}>
          {sources.map((source) => (
            <Source key={JSON.stringify(source)} source={source} now={now} />
          ))}
        </Section>
      )}
    </>
  );
}

function Source({ source: { label, url, updatedAt }, now }: { source: AnswerSource; now: Date }) {
  const address = safe(url);
  const day = dayName(updatedAt, now);
  return (
    <div className="ask-row">
      <ListRow
        title={label}
        note={en.asking.updated(day === en.time.today ? null : day, timeOf(updatedAt))}
        icon="link"
        end={
          address && (
            <Button variant="plain" size="sm" href={address}>
              {en.task.openIn(new URL(address).hostname)}
            </Button>
          )
        }
      />
    </div>
  );
}

/** An agent gave the address, so it is a link only when it is a safe one. */
function safe(url: string | null): string | null {
  if (url === null || !URL.canParse(url)) return null;
  return new URL(url).protocol === 'https:' ? url : null;
}

/** "Today, 08:50", as the frame has it, or the day alone. */
function asked(time: string, now: Date): string {
  const day = dayName(time, now);
  const name = `${day.charAt(0).toUpperCase()}${day.slice(1)}`;
  return day === en.time.today ? `${name}, ${timeOf(time)}` : name;
}
