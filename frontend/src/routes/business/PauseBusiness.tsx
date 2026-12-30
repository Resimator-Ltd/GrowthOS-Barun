import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog } from '../../ui';

/** Asks before a business is paused (R2-Biz-PauseConfirm-Plain). */
export function PauseBusiness(props: {
  name: string;
  agents: number;
  busy: boolean;
  onPause: () => void;
  onClose: () => void;
}) {
  const { name, agents, busy, onPause, onClose } = props;
  const close = useCarefulClose(busy, onClose);
  const { keeps, stops, startAgain } = en.business.pausing;
  return (
    <Dialog
      open
      title={en.agent.pauseAsk(name)}
      onClose={close}
      actions={
        <>
          <Button variant="brand" busy={busy} onClick={onPause}>
            {en.business.pauseIt}
          </Button>
          <Button onClick={close}>{en.business.keepRunning}</Button>
        </>
      }
    >
      <p className="ty-ui">{en.business.pauseText(agents)}</p>
      <dl className="ty-ui business-facts">
        {[keeps, stops, startAgain].map(([what, says]) => (
          <div key={what}>
            <dt>{what}</dt>
            <dd>{says}</dd>
          </div>
        ))}
      </dl>
    </Dialog>
  );
}
