import type { OneMemory } from '../../api/memory';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog } from '../../ui';

/** Asks before a memory is deleted (R7-Memory-Delete), or a rule is taken back (F33). */
export function Delete(props: {
  one: OneMemory;
  busy: boolean;
  onDelete: () => void;
  onClose: () => void;
}) {
  const { one, busy, onDelete, onClose } = props;
  const close = useCarefulClose(busy, onClose);
  const words = one.isRule
    ? {
        ask: en.memory.ruleAsk,
        text: en.memory.ruleText,
        yes: en.memory.ruleEnd,
        no: en.memory.ruleKeep,
      }
    : {
        ask: en.memory.deleteAsk,
        text: en.memory.deleteText,
        yes: en.memory.delete,
        no: en.memory.keep,
      };
  return (
    <Dialog
      open
      title={words.ask}
      onClose={close}
      actions={
        <>
          <Button variant="danger" busy={busy} onClick={onDelete}>
            {words.yes}
          </Button>
          <Button onClick={close}>{words.no}</Button>
        </>
      }
    >
      <p className="ty-ui">
        {/* Whatever was written, it cannot turn our own words around. */}
        <bdi>{en.memory.quoted(one.text)}</bdi> {words.text}
      </p>
    </Dialog>
  );
}
