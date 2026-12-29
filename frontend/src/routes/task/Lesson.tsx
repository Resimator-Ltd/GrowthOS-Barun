import { type ChangeEvent, useState } from 'react';

import { type Audience, type Follower, saveLesson } from '../../api/memory';
import { NoAnswer } from '../../api/settings';
import type { OneTask } from '../../api/tasks';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field, RadioGroup } from '../../ui';
import { LONGEST } from './SendBack';

/** Asks what to do differently next time, and who should follow it (R2-Task-Lesson). */
export function Lesson(props: {
  task: OneTask;
  onSaved: (who: Audience) => void;
  onClose: () => void;
}) {
  const { task, onSaved, onClose } = props;
  const { agent, business } = task;
  const [text, setText] = useState('');
  // Everyone in the business is not the agent of a shared team, who did the work.
  const [who, setWho] = useState<Follower>(task.isInBusiness ? 'business' : 'agent');
  const [wrong, setWrong] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = useCarefulClose(busy, onClose);
  const followers: { value: Follower; label: string }[] = [
    { value: 'agent', label: agent.name },
    ...(business === null
      ? []
      : [{ value: 'business' as const, label: en.memory.everyoneIn(business.name) }]),
    { value: 'role', label: en.task.everyRole(agent.role) },
  ];

  async function save() {
    if (text.trim() === '') {
      setWrong(en.task.sayLesson);
      return;
    }
    if (text.length > LONGEST) {
      setWrong(en.task.tooLong);
      return;
    }
    setBusy(true);
    try {
      onSaved(await saveLesson(task.id, text.trim(), who));
    } catch (error) {
      if (!(error instanceof NoAnswer)) throw error;
      // Sent a second time it would stand there twice, so nobody is told to try again.
      setWrong(error.failure === 'unreadable-request' ? en.task.sayLesson : en.task.lessonUnsure);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open
      title={en.task.differently}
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
            {en.task.saveLesson}
          </Button>
          <Button onClick={close}>{en.task.noLesson}</Button>
        </>
      }
    >
      <Field
        label={en.task.lessonWords}
        multiline
        value={text}
        {...(wrong !== null && { error: wrong })}
        onChange={(event: ChangeEvent<HTMLTextAreaElement>) => {
          setText(event.target.value);
          setWrong(null);
        }}
      />
      <div className="task-after">
        <RadioGroup
          label={en.task.whoFollows}
          options={followers}
          value={who}
          onChange={(value: string) => {
            setWho(followers.find((one) => one.value === value)?.value ?? 'agent');
          }}
        />
      </div>
    </Dialog>
  );
}
