import { type ChangeEvent, useState } from 'react';

import type { PlanGoal } from '../../api/business';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field } from '../../ui';
import { LONGEST } from '../task/SendBack';

/** The server takes no larger one. */
const LARGEST = 1_000_000_000;

/** Reads a whole number above 0, also with spaces or commas between its thousands. */
function numberOf(written: string): number | null {
  const digits = written.replace(/[\s,]/g, '');
  const number = /^\d+$/.test(digits) ? Number(digits) : 0;
  return number > 0 ? number : null;
}

/** Asks for another goal (R2-Biz-Goal), or for the first one. */
export function ChangeGoal(props: {
  goal: PlanGoal | null;
  busy: boolean;
  /** Gives what is wrong, or null when it is saved. */
  onSave: (text: string, target: number) => Promise<string | null>;
  onClose: () => void;
}) {
  const { busy, onSave, onClose } = props;
  // What was there when it was opened. A change that comes meanwhile does not change the question.
  const [goal] = useState(props.goal);
  const [text, setText] = useState(goal?.text ?? '');
  const [target, setTarget] = useState(goal ? String(goal.target) : '');
  const [wrong, setWrong] = useState<{ text?: string; target?: string }>({});
  const close = useCarefulClose(busy, onClose);

  async function save() {
    const number = numberOf(target);
    if (text.trim() === '') setWrong({ text: en.business.sayGoal });
    else if (text.length > LONGEST) setWrong({ text: en.task.tooLong });
    else if (number === null) setWrong({ target: en.business.wholeNumber });
    else if (number > LARGEST) setWrong({ target: en.business.tooLarge });
    else {
      const why = await onSave(text.trim(), number);
      setWrong(why === null ? {} : { target: why });
    }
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
          {...(goal?.reached && { hint: en.business.nowAt(goal.reached.amount) })}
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
