import { useNavigate } from '@tanstack/react-router';
import type { ReactNode } from 'react';

import type { WrittenTask } from '../../api/asking';
import { useChanges } from '../../api/changes';
import { en } from '../../messages/en';
import { timeOf } from '../../shell/when';
import { Banner, Button, Question, Section } from '../../ui';

/** What came of "Turn this into a task" (R3-Ask-Task). While it is written, and when nothing came of it, the talk
 * itself says so. */
export function Written(props: { task: WrittenTask; onUndo: () => void; actions: ReactNode }) {
  const { task, onUndo, actions } = props;
  const { question } = task;
  const navigate = useNavigate();
  const change = useChanges().of(question ?? '');
  const how = howItStands(task);
  if (how === null) return null;
  const open = () => {
    void navigate({ to: '/inbox/$questionId', params: { questionId: question ?? '' } });
  };
  // Only a "no" was meant to undo the task. A "yes" that failed belongs to the page of the question.
  const notUndone = change?.kind === 'answer' && change.choice === 'no' ? change.failed : null;
  const said = en.asking.task(task.who?.name ?? null, task.title ?? '');
  return (
    <Section>
      {question !== null && notUndone && (
        <div className="inbox-lost">
          <Banner
            title={notUndone.connection ? en.task.maybeNotUndone : en.task.notUndone}
            tone="act"
            {...(!notUndone.final && { action: en.inbox.sendAgain, onAction: onUndo })}
          >
            {notUndone.connection
              ? en.inbox.dropped(timeOf(notUndone.at))
              : (notUndone.reason ?? en.errors.tryLater)}
          </Banner>
        </div>
      )}
      <Question
        answered={`${said} ${how}`}
        {...(task.state === 'asked' && !change?.under && { onUndo })}
      />
      <div className="ask-actions">
        {question !== null && (
          <Button variant={task.state === 'asked' ? 'turn' : 'quiet'} onClick={open}>
            {en.task.openQuestion}
          </Button>
        )}
        {task.task !== null && (
          <Button
            variant="quiet"
            onClick={() => {
              void navigate({ to: '/task/$taskId', params: { taskId: task.task ?? '' } });
            }}
          >
            {en.agent.openTask}
          </Button>
        )}
        {task.state === 'over' ? (
          actions
        ) : (
          <Button
            variant="quiet"
            onClick={() => {
              void navigate({ to: '/overview' });
            }}
          >
            {en.inbox.backToOverview}
          </Button>
        )}
      </div>
    </Section>
  );
}

/** Goes on after the task. Nothing when there is none to tell of. */
function howItStands({ state, needs }: WrittenTask): string | null {
  switch (state) {
    case 'asked':
      return en.asking.needsYes(listed(needs.map((need) => en.asking.does[need])));
    case 'agreed':
      return en.asking.startsSoon;
    case 'stopped':
      return en.asking.wasStopped;
    case 'started':
      return en.asking.hasStarted;
    case 'over':
      return en.asking.doesNotStart;
    case 'writing':
    case 'failed':
      return null;
  }
}

function listed(all: string[]): string {
  const last = all.at(-1) ?? '';
  return all.length < 2 ? last : en.asking.andLast(all.slice(0, -1).join(', '), last);
}
