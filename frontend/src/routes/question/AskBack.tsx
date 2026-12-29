import { useQuery, useQueryClient } from '@tanstack/react-query';
import { type RefObject, useState } from 'react';

import { askBack, askedBackQuery } from '../../api/asking';
import { questionQuery } from '../../api/inbox';
import { NoAnswer } from '../../api/settings';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { goOnAt } from '../../shell/page-parts';
import { AskBar, Banner, Section } from '../../ui';
import { After, Lines, Lost, type NotSent, useField, withQuestion } from '../ask/talk';

/** The owner asks whoever asked, before answering (R1-Question-AskBack). It answers nothing, and the
 * deadline stays. Once there is an answer, what was said can still be read. */
export function AskBack(props: {
  id: string;
  name: string;
  isOpen: boolean;
  now: Date;
  bar: RefObject<HTMLDivElement>;
}) {
  const { id, name, isOpen, now, bar } = props;
  const asked = useQuery({ ...askedBackQuery(id), refetchInterval: ASK_EVERY });
  const queries = useQueryClient();
  const [notSent, setNotSent] = useState<(NotSent & { before: string | null }) | null>(null);
  const [onItsWay, setOnItsWay] = useState<string | null>(null);
  const isBusy = onItsWay !== null;
  useField(bar, isBusy);

  async function send(text: string) {
    if (isBusy) return;
    setNotSent(null);
    setOnItsWay(text);
    try {
      const talk = await askBack(id, text);
      await queries.cancelQueries(askedBackQuery(id));
      queries.setQueryData(askedBackQuery(id).queryKey, talk);
      // The answer can be there already, and what tells of it was not heard.
      void queries.invalidateQueries(askedBackQuery(id));
    } catch (error) {
      if (!(error instanceof NoAnswer)) throw error;
      const certain = error.failure !== 'no-answer';
      setNotSent({ text, certain, before: known?.id ?? null });
      // It may have arrived all the same, and the question can be over.
      void queries.invalidateQueries(askedBackQuery(id));
      void queries.invalidateQueries(questionQuery(id));
    } finally {
      setOnItsWay(null);
    }
  }

  const field = () => bar.current?.querySelector('input');
  const known = asked.data ?? null;
  const talk = onItsWay === null ? known : withQuestion(known, onItsWay, now);
  const failed = asked.data === undefined && asked.errorUpdateCount > 0;
  // It arrived after all, when the talk has gone on with it.
  const question = known?.lines.findLast(({ kind }) => kind === 'question');
  const arrived =
    notSent?.certain === false && known?.id !== notSent.before && question?.text === notSent.text;
  if (arrived) setNotSent(null);
  return (
    <div className="ask question-ask" hidden={!isOpen && !talk}>
      {(isOpen || talk) && (
        <Section title={en.question.askFirst}>
          {failed && (
            <Banner
              title={en.errors.connectionLost}
              tone="offline"
              action={en.errors.tryAgain}
              onAction={() => {
                void asked.refetch();
              }}
            />
          )}
          {talk && <Lines talk={talk} />}
        </Section>
      )}
      {talk && (
        <After
          talk={talk}
          now={now}
          {...(isOpen && {
            onAgain: (text: string) => {
              goOnAt(field());
              void send(text);
            },
          })}
        />
      )}
      {isOpen && notSent && (
        <Lost
          notSent={notSent}
          onAgain={() => {
            goOnAt(field());
            void send(notSent.text);
          }}
        />
      )}
      {/* It stays when the question is answered, so that an undo finds what was typed. */}
      <div ref={bar} className="go-section" hidden={!isOpen}>
        <AskBar
          mode="ask"
          placeholder={en.asking.ask(name)}
          onSend={(_, text) => void send(text)}
        />
      </div>
    </div>
  );
}
