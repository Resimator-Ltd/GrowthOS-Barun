import { type ChangeEvent, useRef, useState } from 'react';

import { type Access, accessQuery, type CanConnect, connectProvider } from '../../api/access';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field, Select } from '../../ui';
import { readLimit, signOf } from './limit';

/** The owner pastes a key, and the provider is asked whether it is right before anything is kept
 * (R7-Access-Provider). The key is only here, and gone when the dialog closes. */
export function ConnectDialog(props: {
  all: CanConnect[];
  first: string;
  onConnected: (name: string) => void;
  onClose: () => void;
}) {
  const { first, onConnected, onClose } = props;
  // As they were when it opened. Another window can connect one meanwhile, and the owner hears that here.
  const [all] = useState(props.all);
  const { busy, tell } = useTell<Access>(accessQuery.queryKey);
  const [name, setName] = useState(first);
  const [key, setKey] = useState('');
  const [limit, setLimit] = useState('');
  const [wrong, setWrong] = useState<{ key?: string; limit?: string }>({});
  const keyField = useRef<HTMLDivElement>(null);
  const limitField = useRef<HTMLDivElement>(null);
  const close = useCarefulClose(busy, onClose);
  const one = all.find((known) => known.name === name) ?? all[0];
  if (!one) return null;
  const { currency, hosted } = one;

  function say(what: { key?: string; limit?: string }) {
    setWrong(what);
    const field = what.key === undefined ? limitField : keyField;
    field.current?.querySelector('input')?.focus();
  }

  async function connect() {
    if (key.trim() === '') {
      say({ key: en.access.noKeyYet });
      return;
    }
    const cents = readLimit(limit, currency);
    if (typeof cents === 'string') {
      say({ limit: cents });
      return;
    }
    setWrong({});
    const why = await tell(connectProvider(name, key, cents), ({ providers }) =>
      providers.some((known) => known.name === name && known.connected),
    );
    if (!why) onConnected(name);
    else if (why.failure === 'key-refused') say({ key: en.access.keyRefused(name) });
    else if (why.failure === 'provider-connected') say({ key: en.access.connectedMeanwhile(name) });
    else {
      const says = why.certain ? en.access.notConnected : en.access.maybeNotConnected;
      say({ key: says(name, why.text) });
    }
  }

  return (
    <Dialog
      open
      title={en.access.add}
      onClose={close}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            onClick={() => {
              void connect();
            }}
          >
            {en.access.connectAndTest}
          </Button>
          <Button onClick={close}>{en.access.noLimitNow}</Button>
        </>
      }
    >
      <div className="access-fields">
        <Select
          label={en.access.which}
          options={all.map((known) => ({ value: known.name, label: known.name }))}
          value={one.name}
          onChange={(value: string) => {
            setName(value);
            // A key is of one provider, and never goes to another one.
            setKey('');
            setWrong({});
          }}
        />
        <div ref={keyField}>
          <Field
            label={en.access.key}
            type="password"
            autoComplete="off"
            placeholder={en.access.pasteKey}
            hint={en.access.keyHint}
            value={key}
            {...(wrong.key !== undefined && { error: wrong.key })}
            onChange={(event: ChangeEvent<HTMLInputElement>) => {
              setKey(event.target.value);
              setWrong({});
            }}
          />
        </div>
        <dl className="ty-ui access-facts">
          <dt>{en.access.where}</dt>
          <dd>{en.access.runs[hosted]}</dd>
        </dl>
        <div ref={limitField}>
          <Field
            label={en.access.limit}
            prefix={signOf(currency)}
            inputMode="numeric"
            hint={en.access.limitHint}
            value={limit}
            {...(wrong.limit !== undefined && { error: wrong.limit })}
            onChange={(event: ChangeEvent<HTMLInputElement>) => {
              setLimit(event.target.value);
              setWrong({});
            }}
          />
        </div>
      </div>
    </Dialog>
  );
}
