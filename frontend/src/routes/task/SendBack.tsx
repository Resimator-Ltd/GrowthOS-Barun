import { type ChangeEvent, useState } from 'react';

import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field } from '../../ui';

/** In letters. The server takes a little more, whatever they are. */
export const LONGEST = 2000;

/** Asks what should change before a task goes back (R2-Task-SendBack). `onSend` gives what is wrong, when
 * it was not sent. */
export function SendBack(props: {
  name: string;
  busy: boolean;
  onSend: (text: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const { name, busy, onSend, onClose } = props;
  const [text, setText] = useState('');
  const [wrong, setWrong] = useState<string | null>(null);
  const close = useCarefulClose(busy, onClose);

  async function send() {
    if (text.trim() === '') setWrong(en.task.sayWhat);
    else if (text.length > LONGEST) setWrong(en.task.tooLong);
    else setWrong(await onSend(text));
  }

  return (
    <Dialog
      open
      title={en.task.sendBackTo(name)}
      onClose={close}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            onClick={() => {
              void send();
            }}
          >
            {en.task.sendBack}
          </Button>
          <Button onClick={close}>{en.task.leave}</Button>
        </>
      }
    >
      <Field
        label={en.task.whatToChange}
        multiline
        value={text}
        {...(wrong !== null && { error: wrong })}
        onChange={(event: ChangeEvent<HTMLTextAreaElement>) => {
          setText(event.target.value);
          setWrong(null);
        }}
      />
      <p className="ty-small inbox-soft task-after">{en.task.startsAfter(name)}</p>
    </Dialog>
  );
}
