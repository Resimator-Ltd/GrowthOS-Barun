import { useChanges } from '../../api/changes';
import type { Inbox } from '../../api/questions';
import { en } from '../../messages/en';
import { Banner, Section } from '../../ui';

/** Says of each Undo that failed that the answer still counts, for as long as it could be undone. */
export function NotUndone(props: { inbox: Inbox; now: Date; onUndo: (id: string) => void }) {
  const { inbox, now, onUndo } = props;
  const { failed } = useChanges();
  return failed
    .filter(({ id, kind }) => {
      const answered = inbox.answeredToday.find((one) => one.id === id);
      return kind === 'undo' && answered && new Date(answered.undoUntil) > now;
    })
    .map(({ id, failed: why }) => (
      <Section key={id}>
        <Banner
          title={en.inbox.notUndone}
          tone="act"
          action={en.errors.tryAgain}
          onAction={() => {
            onUndo(id);
          }}
        >
          {why?.reason ?? en.inbox.notUndoneText}
        </Banner>
      </Section>
    ));
}
