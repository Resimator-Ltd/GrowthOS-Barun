import { useRef, useState } from 'react';

import { type Access, accessQuery, type ModelProvider, replaceKey } from '../../api/access';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog } from '../../ui';
import { KeyField } from './KeyField';

/** Another key for a provider that is connected. The old one stays until the new one was tried. */
export function KeyDialog(props: {
  provider: ModelProvider;
  onReplaced: () => void;
  onClose: () => void;
}) {
  const { provider, onReplaced, onClose } = props;
  const { id, name } = provider;
  const { busy, tell } = useTell<Access>(accessQuery.queryKey);
  const [key, setKey] = useState('');
  const [wrong, setWrong] = useState<string>();
  const field = useRef<HTMLDivElement>(null);
  const close = useCarefulClose(busy, onClose);

  function say(what: string) {
    setWrong(what);
    field.current?.querySelector('input')?.focus();
  }

  async function replace() {
    if (key.trim() === '') {
      say(en.access.noKeyYet);
      return;
    }
    setWrong(undefined);
    // A new day beside the key does not say whose key it is: another window can have replaced it. So only the server
    // itself says that this one counts.
    const why = await tell(replaceKey(id, key), () => false);
    if (!why) onReplaced();
    else if (why.failure === 'key-refused') say(en.access.keyRefused(name));
    else {
      const isCertain = why.refused || why.failure === 'not-found';
      say((isCertain ? en.access.keyStays : en.access.keyMayStay)(why.text));
    }
  }

  return (
    <Dialog
      open
      title={en.access.replaceKeyOf(name)}
      onClose={close}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            onClick={() => {
              void replace();
            }}
          >
            {en.access.testAndReplace}
          </Button>
          <Button onClick={close}>{en.access.keepKey}</Button>
        </>
      }
    >
      <div className="access-fields">
        <p className="ty-ui">{en.access.replaceText(name)}</p>
        {en.access.first[name] !== undefined && <p className="ty-ui">{en.access.first[name]}</p>}
        <KeyField
          place={field}
          value={key}
          wrong={wrong}
          onChange={(typed) => {
            setKey(typed);
            setWrong(undefined);
          }}
        />
      </div>
    </Dialog>
  );
}
