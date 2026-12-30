import { useNavigate } from '@tanstack/react-router';
import { type RefObject, useState } from 'react';

import { useChanges } from '../../api/changes';
import type { AnsweredQuestion, Choice, Inbox, OpenQuestion } from '../../api/questions';
import { en } from '../../messages/en';
import { goOnAt, useStoodStill, useToast } from '../../shell/page-parts';
import { Question, Section, Toast } from '../../ui';
import { NotSaved } from '../inbox/NotSaved';
import './question.css';

type Changes = ReturnType<typeof useChanges>;
type Changed = NonNullable<ReturnType<Changes['of']>>;

/** The question that is asked here. One whose answer is under way or did not arrive comes first, or a newer
 * question would hide that. */
function nextOf(inbox: Inbox, changes: Changes): OpenQuestion | undefined {
  const unfinished = inbox.open.find(({ id }) => {
    const change = changes.of(id);
    return change?.kind === 'answer' && (change.under || change.failed);
  });
  return unfinished ?? inbox.open[0];
}

/** Answering questions on another page than the inbox. `inbox` holds those that are asked there, and `top` is
 * the part in which they stand. */
export function useAnswering(inbox: Inbox, top: RefObject<HTMLElement | null>) {
  const changes = useChanges();
  const [answered, setAnswered] = useToast<string>();
  const [last, setLast] = useState<string | null>(null);

  // What is pressed goes. Not to the next question: a key that is held down would answer it.
  async function answer(id: string, choice: Choice) {
    goOnAt(top.current);
    setAnswered(null);
    setLast(id);
    if (await changes.answer(id, choice)) setAnswered(id);
  }
  async function undo(id: string) {
    goOnAt(top.current);
    setAnswered(null);
    await changes.undo(id);
  }

  // A refused answer whose question is gone. The next question stands in its place, so nobody would hear
  // of it otherwise.
  const lastChange = last === null ? undefined : changes.of(last);
  const refused =
    lastChange?.kind === 'answer' &&
    lastChange.failed &&
    !inbox.open.some(({ id }) => id === last) &&
    // One that arrived although its word was lost is no refusal.
    (lastChange.failed.reason !== null || !inbox.answeredToday.some(({ id }) => id === last))
      ? lastChange
      : null;
  return {
    answer: (id: string, choice: Choice) => {
      void answer(id, choice);
    },
    undo: (id: string) => {
      void undo(id);
    },
    refused,
    done: inbox.answeredToday.find(({ id }) => id === answered),
    next: nextOf(inbox, changes),
  };
}

export function Refused({ change: { id, failed } }: { change: Changed }) {
  const navigate = useNavigate();
  if (!failed) return null;
  return (
    <Section>
      <NotSaved
        failed={failed}
        always={false}
        gone
        onOpen={() => {
          void navigate({ to: '/inbox/$questionId', params: { questionId: id } });
        }}
      />
    </Section>
  );
}

export function Done(props: { answered: AnsweredQuestion; onUndo: (id: string) => void }) {
  const { answered, onUndo } = props;
  return (
    <div className="inbox-toast">
      <Toast
        action={en.inbox.undo}
        onAction={() => {
          onUndo(answered.id);
        }}
      >
        {en.inbox.sentence(answered.short)}
      </Toast>
    </div>
  );
}

interface Asked {
  question: OpenQuestion;
  onAnswer: (id: string, choice: Choice) => void;
  /** Over the whole width, as on Overview. */
  wide?: boolean;
}

/** One question, with how far its answer is. */
export function AnswerHere({ question, onAnswer, wide }: Asked) {
  const { id } = question;
  const change = useChanges().of(id);
  const navigate = useNavigate();
  const given = change?.kind === 'answer' ? change : null;
  return (
    <>
      {given?.failed && (
        <div className="inbox-lost">
          <NotSaved
            failed={given.failed}
            always={given.always}
            onSend={() => {
              onAnswer(id, given.choice);
            }}
            onOpen={() => {
              void navigate({ to: '/inbox/$questionId', params: { questionId: id } });
            }}
          />
        </div>
      )}
      {given?.under ? (
        <Question answered={question[given.choice]} />
      ) : (
        <NextQuestion key={id} question={question} onAnswer={onAnswer} wide={wide === true} />
      )}
    </>
  );
}

/** The question that can be answered here. When another one takes its place, it is a part of its own, so
 * that the keyboard does not slide from one to the other. */
function NextQuestion({ question, onAnswer, wide = false }: Asked) {
  const { id, agent, why, yes, no } = question;
  const stoodStill = useStoodStill(id);
  const answer = (choice: Choice) => {
    if (stoodStill()) onAnswer(id, choice);
  };
  return (
    <Question
      wide={wide}
      question={question.question}
      why={why}
      name={agent.name}
      role={agent.role}
      {...(agent.face && { face: agent.face })}
      yes={yes}
      no={no}
      onYes={() => {
        answer('yes');
      }}
      onNo={() => {
        answer('no');
      }}
    />
  );
}
