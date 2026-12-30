import { type ReactNode, type RefObject, useEffect } from 'react';

import type { AnswerSource, Talk as Talked, TalkLine } from '../../api/asking';
import { en } from '../../messages/en';
import { dayName, timeOf } from '../../shell/when';
import { AgentState, Banner, Button, ListRow, Section, Talk } from '../../ui';
import { LONGEST } from '../task/SendBack';
import './ask.css';

/** A question that did not reach the server, or perhaps did. */
export interface NotSent {
  text: string;
  /** Whether the server said no. Otherwise nobody knows. */
  certain: boolean;
}

/** The field of the design system takes no limit, and the server refuses what is longer. One question goes at
 * a time, and nothing that is typed meanwhile is lost. A page can get a new field at any time. */
export function useField(bar: RefObject<HTMLElement | null>, isBusy: boolean, longest = LONGEST) {
  useEffect(() => {
    const field = bar.current?.querySelector('input');
    if (!field) return;
    field.maxLength = longest;
    field.readOnly = isBusy;
  });
}

/** The talk with a question that the server has not taken yet. */
export function withQuestion(talk: Talked | null, text: string, now: Date): Talked {
  const line = { who: null, kind: 'question', text, at: now.toISOString() } as const;
  const { lines, ...rest } = talk ?? { id: '', to: null, lines: [], sources: [], task: null };
  // Asking goes on after a failure, and why there was none is no part of it.
  const said = lines.at(-1)?.kind === 'failure' ? lines.slice(0, -1) : lines;
  return { ...rest, state: 'looking', task: null, lines: [...said, line] };
}

/** A question that was not sent stands here, so that it is not lost. */
export function Lost(props: {
  notSent: NotSent;
  onAgain: () => void;
  /** What was not sent, when it is no question: the title when that is certain, and when nobody knows. */
  titles?: readonly [string, string];
}) {
  const { notSent, onAgain, titles = [en.asking.notSent, en.asking.maybeNotSent] } = props;
  const { text, certain } = notSent;
  return (
    <Section>
      <Banner
        title={titles[certain ? 0 : 1]}
        tone="act"
        action={en.errors.tryAgain}
        onAction={onAgain}
      >
        <p>{text}</p>
        <p>{certain ? en.errors.tryLater : en.errors.checkConnection}</p>
      </Banner>
    </Section>
  );
}

/** What was said. An agent that still looks has three moving dots behind each step. */
export function Lines({ talk: { lines, state, task } }: { talk: Talked }) {
  const last = lines.at(-1);
  // Why there is no answer to the last question stands under the talk, and so does its task.
  const isUnder = last?.kind === 'failure' || last?.kind === 'task';
  const said = isUnder ? lines.slice(0, -1) : lines;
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
            text:
              line.kind === 'task' ? en.asking.task(line.who?.name ?? null, line.text) : line.text,
            time: timeOf(line.at),
            step: line.kind === 'step' && isOpen(lines, line),
          };
        })}
      />
      {state === 'looking' && (last?.kind === 'question' || task !== null) && (
        <div className="ask-looking">
          <AgentState state="looking">
            {task === null ? en.asking.looking : en.asking.writing}
          </AgentState>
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

/** What stands under a talk: where it comes from, or why there is no answer, and what can be done with it. */
export function After(props: {
  talk: Talked;
  now: Date;
  onAgain?: (text: string) => void;
  actions?: ReactNode;
}) {
  const { talk, now, onAgain, actions } = props;
  const { state, lines, task } = talk;
  const hasActions = actions !== undefined;
  // What came of the answer stands in their place.
  const sources = task === null ? talk.sources : [];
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
        title={task === null ? en.asking.noAnswer : en.asking.noTask}
        tone="act"
        {...(question &&
          onAgain && {
            action: en.errors.tryAgain,
            onAction: () => {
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
      {(banner !== null || (hasActions && sources.length === 0)) && (
        <Section>
          {banner}
          {sources.length === 0 && actions}
        </Section>
      )}
      {sources.length > 0 && (
        <Section title={en.asking.from}>
          {sources.map((source) => (
            <Source key={JSON.stringify(source)} source={source} now={now} />
          ))}
          {actions}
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
