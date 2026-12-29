import { type ChangeEvent, useState } from 'react';

import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field } from '../../ui';
import { LONGEST } from '../task/SendBack';

/** Gives a memory other words (R7-Memory-Correct). `onSave` gives what is wrong, when it was not saved. */
export function Correct(props: {
  text: string;
  busy: boolean;
  onSave: (text: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const { busy, onSave, onClose } = props;
  const [text, setText] = useState(props.text);
  const [wrong, setWrong] = useState<string | null>(null);
  const close = useCarefulClose(busy, onClose);

  async function save() {
    if (text.trim() === '') setWrong(en.memory.sayWhat);
    else if (text.length > LONGEST) setWrong(en.task.tooLong);
    else setWrong(await onSave(text));
  }

  return (
    <Dialog
      open
      title={en.memory.correctThis}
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
            {en.memory.saveCorrection}
          </Button>
          <Button onClick={close}>{en.memory.keepOld}</Button>
        </>
      }
    >
      <Field
        label={en.memory.whatIsTrue}
        multiline
        value={text}
        {...(wrong !== null && { error: wrong })}
        onChange={(event: ChangeEvent<HTMLTextAreaElement>) => {
          setText(event.target.value);
          setWrong(null);
        }}
      />
      <p className="ty-small inbox-soft memory-after">{en.memory.oldWording}</p>
    </Dialog>
  );
}
