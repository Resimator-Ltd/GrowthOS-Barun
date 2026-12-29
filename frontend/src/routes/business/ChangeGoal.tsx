import { type ChangeEvent, useState } from 'react';

import type { PlanGoal } from '../../api/business';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field } from '../../ui';
import { LONGEST } from '../task/SendBack';

/** The server takes no larger one. */
const LARGEST = 1_000_000_000;

/** Reads a whole number above 0. Spaces and commas are taken only between thousands, because anywhere else a
 * comma can be the one of a fraction. */
function numberOf(written: string): number | null {
  const digits = written.trim();
  const isWhole = /^(\d+|\d{1,3}(,\d{3})+|\d{1,3}(\s\d{3})+)$/.test(digits);
  const number = isWhole ? Number(digits.replace(/[\s,]/g, '')) : 0;
  return number > 0 ? number : null;
}

/** What is wrong with the words or with the target. */
export interface Wrong {
  text?: string;
  target?: string;
}

/** Asks for another goal (R2-Biz-Goal), or for the first one. */
export function ChangeGoal(props: {
  goal: PlanGoal | null;
  busy: boolean;
  /** Gives what is wrong, or null when it is saved. */
  onSave: (text: string, target: number) => Promise<Wrong | null>;
  onClose: () => void;
}) {
  const { goal: is, busy, onSave, onClose } = props;
  // The one that the owner has seen. Another window or an agent can set another one meanwhile.
  const [goal, setGoal] = useState(is);
  const [text, setText] = useState(goal?.text ?? '');
  const [target, setTarget] = useState(goal ? String(goal.target) : '');
  const [wrong, setWrong] = useState<Wrong>({});
  const close = useCarefulClose(busy, onClose);

  async function save() {
    const number = numberOf(target);
    if (text.trim() === '') setWrong({ text: en.business.sayGoal });
    else if (text.length > LONGEST) setWrong({ text: en.task.tooLong });
    else if (number === null) setWrong({ target: en.business.wholeNumber });
    else if (number > LARGEST) setWrong({ target: en.business.tooLarge });
    else if (is && (is.text !== goal?.text || is.target !== goal.target)) {
      setGoal(is);
      setWrong({ target: en.business.meanwhile(is.text, is.target) });
    } else setWrong((await onSave(text.trim(), number)) ?? {});
  }

  return (
    <Dialog
      open
      title={goal ? en.business.changeTitle : en.business.setTitle}
      onClose={close}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            onClick={() => {
              void save();
            }}
          >
            {en.business.saveGoal}
          </Button>
          <Button onClick={close}>{goal ? en.business.keepGoal : en.business.noGoalNow}</Button>
        </>
      }
    >
      <Field
        label={en.business.goal}
        value={text}
        {...(wrong.text !== undefined && { error: wrong.text })}
        onChange={(event: ChangeEvent<HTMLInputElement>) => {
          setText(event.target.value);
          setWrong({});
        }}
      />
      <div className="business-target">
        <Field
          label={en.business.target}
          inputMode="numeric"
          value={target}
          {...(is?.reached && { hint: en.business.nowAt(is.reached.amount) })}
          {...(wrong.target !== undefined && { error: wrong.target })}
          onChange={(event: ChangeEvent<HTMLInputElement>) => {
            setTarget(event.target.value);
            setWrong({});
          }}
        />
      </div>
    </Dialog>
  );
}
