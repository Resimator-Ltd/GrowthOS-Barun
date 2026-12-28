import { en } from '../../messages/en';
import { Button, Dialog } from '../../ui';

/** Asks before everything stops (R8-Stop-Confirm). The keyboard starts at the button that closes it, so
 * Enter alone stops nothing. */
export function StopDialog(props: { agents: number; onStop: () => void; onKeep: () => void }) {
  const { agents, onStop, onKeep } = props;
  return (
    <Dialog
      open
      title={agents > 1 ? en.stop.ask(String(agents)) : en.stop.askAll}
      onClose={onKeep}
      actions={
        <>
          <Button variant="danger" onClick={onStop}>
            {en.stop.button}
          </Button>
          <Button onClick={onKeep}>{en.stop.keep}</Button>
        </>
      }
    >
      <p className="ty-ui">{en.stop.askText}</p>
      <dl className="ty-ui settings-facts">
        <dt>{en.stop.keepsRunning}</dt>
        <dd>{en.stop.keepsRunningText}</dd>
        <dt>{en.stop.stops}</dt>
        <dd>{en.stop.stopsText}</dd>
        <dt>{en.stop.startAgain}</dt>
        <dd>{en.stop.startAgainText}</dd>
      </dl>
    </Dialog>
  );
}
