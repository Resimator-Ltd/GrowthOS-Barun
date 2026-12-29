import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog } from '../../ui';

/** Asks before an agent is paused (R2-Agent-PauseConfirm). */
export function PauseDialog(props: {
  name: string;
  busy: boolean;
  onPause: () => void;
  onClose: () => void;
}) {
  const { name, busy, onPause, onClose } = props;
  const close = useCarefulClose(busy, onClose);
  return (
    <Dialog
      open
      title={en.agent.pauseAsk(name)}
      onClose={close}
      actions={
        <>
          <Button variant="brand" busy={busy} onClick={onPause}>
            {en.agent.pause(name)}
          </Button>
          <Button onClick={close}>{en.agent.keepWorking(name)}</Button>
        </>
      }
    >
      <p className="ty-ui">{en.agent.pauseText(name)}</p>
    </Dialog>
  );
}
