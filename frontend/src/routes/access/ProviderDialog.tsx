import { type ChangeEvent, useState } from 'react';

import type { ModelProvider } from '../../api/access';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, Field } from '../../ui';
import { amountsOf, limitOf } from '../models/words';
import { readLimit, signOf } from './limit';

/** Where a provider runs, who uses it, and what it may cost (R7-Access-Provider-Manage). Its key is
 * never shown. */
export function ProviderDialog(props: {
  provider: ModelProvider;
  busy: boolean;
  /** Gives what is wrong, or null when it is saved. */
  onSave: (cents: number) => Promise<string | null>;
  onClose: () => void;
}) {
  const { provider, busy, onSave, onClose } = props;
  const { name, hosted, agents, cost, currency } = provider;
  const is = provider.limit?.cents ?? null;
  // The one that the owner has seen. A yes in the inbox or another window can set another one meanwhile.
  const [seen, setSeen] = useState(is);
  const [written, setWritten] = useState(seen === null ? '' : String(seen / 100));
  const [wrong, setWrong] = useState<string | null>(null);
  const close = useCarefulClose(busy, onClose);

  async function save() {
    const limit = readLimit(written, currency);
    if (typeof limit === 'string') setWrong(limit);
    else if (is !== null && is !== seen) {
      setSeen(is);
      setWrong(en.access.limitMeanwhile(limitOf(is, currency)));
    } else setWrong(await onSave(limit));
  }

  return (
    <Dialog
      open
      title={name}
      onClose={close}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            onClick={() => {
              void save();
            }}
          >
            {en.access.saveLimit}
          </Button>
          <Button onClick={close}>
            {seen === null ? en.access.noLimitNow : en.access.keepLimit}
          </Button>
        </>
      }
    >
      <dl className="ty-ui access-facts">
        <dt>{en.access.where}</dt>
        <dd>{en.access.runs[hosted]}</dd>
        <dt>{en.access.usedBy}</dt>
        <dd>{agents === 0 ? en.access.nobody : en.access.agents(agents)}</dd>
        <dt>{en.access.thisMonth}</dt>
        <dd>{amountsOf(cost)}</dd>
      </dl>
      <Field
        label={en.access.limit}
        prefix={signOf(currency)}
        inputMode="numeric"
        hint={en.access.limitHint}
        value={written}
        {...(wrong !== null && { error: wrong })}
        onChange={(event: ChangeEvent<HTMLInputElement>) => {
          setWritten(event.target.value);
          setWrong(null);
        }}
      />
    </Dialog>
  );
}
