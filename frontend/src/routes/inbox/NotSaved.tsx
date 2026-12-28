import type { Change } from '../../api/changes';
import { en } from '../../messages/en';
import { timeOf } from '../../shell/when';
import { Banner } from '../../ui';

/** Says that an answer did not count, and why. `onOpen` leads to the question, on a page that is not the
 * one of that question. */
export function NotSaved(props: {
  failed: NonNullable<Change['failed']>;
  /** The answer had "Always do this". It goes out again only where the box can be seen (R-05). */
  always: boolean;
  /** Nothing when the question can no longer be answered. */
  onSend?: () => void;
  onOpen?: () => void;
  /** The question is no longer open, and what was chosen went with it. */
  gone?: boolean;
}) {
  const { failed, always, onSend, onOpen, gone } = props;
  // What the server refused for good is not sent again.
  const send = failed.final || (always && onOpen) ? undefined : onSend;
  const action = send
    ? { action: en.inbox.sendAgain, onAction: send }
    : onOpen && { action: en.inbox.details, onAction: onOpen };
  return (
    <Banner title={en.inbox.notSaved} tone="act" {...action}>
      {failed.connection ? en.inbox.dropped(timeOf(failed.at)) : failed.reason}
      {!gone && !failed.reason && ` ${en.inbox.stillHere}`}
    </Banner>
  );
}
