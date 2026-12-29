import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog } from '../../ui';

/** Asks before a memory is deleted (R7-Memory-Delete). */
export function Delete(props: {
  text: string;
  busy: boolean;
  onDelete: () => void;
  onClose: () => void;
}) {
  const { text, busy, onDelete, onClose } = props;
  const close = useCarefulClose(busy, onClose);
  return (
    <Dialog
      open
      title={en.memory.deleteAsk}
      onClose={close}
      actions={
        <>
          <Button variant="danger" busy={busy} onClick={onDelete}>
            {en.memory.delete}
          </Button>
          <Button onClick={close}>{en.memory.keep}</Button>
        </>
      }
    >
      <p className="ty-ui">
        {/* Whatever was written, it cannot turn our own words around. */}
        <bdi>{en.memory.quoted(text)}</bdi> {en.memory.deleteText}
      </p>
    </Dialog>
  );
}
