import { useState } from 'react';

import type { KindOfWork, ModelOption } from '../../api/models';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Button, Dialog, RadioGroup, Select } from '../../ui';
import '../models/models.css';
import { amountsOf, kindOf } from '../models/words';

/** Asks which model does one kind of work (R2-Agent-Model). Trying one on past work comes later (F30). */
export function ModelDialog(props: {
  name: string;
  work: KindOfWork;
  busy: boolean;
  /** Gives why nothing was changed, or null when it was. */
  onUse: (work: KindOfWork, model: string, backup: string) => Promise<string | null>;
  onClose: () => void;
}) {
  const { name, work, busy, onUse, onClose } = props;
  const allowed = work.options.filter((one) => one.refused === null);
  const refused = work.options.filter((one) => one.refused !== null);
  const [model, setModel] = useState(work.model);
  // Nothing until the owner takes one, because then it follows the model.
  const [taken, setTaken] = useState<string | null>(null);
  const [wrong, setWrong] = useState<string | null>(null);
  const close = useCarefulClose(busy, onClose);

  const others = allowed.filter((one) => one.id !== model);
  const wanted = [taken, model === work.model ? work.backup : work.model, work.backup];
  const backup = wanted.find((id) => others.some((one) => one.id === id)) ?? others[0]?.id ?? null;

  async function use() {
    if (backup === null) return;
    if (model === work.model && backup === work.backup) onClose();
    else setWrong(await onUse(work, model, backup));
  }

  return (
    <Dialog
      open
      title={en.models.askFor(kindOf(work.kind))}
      onClose={() => {
        // Escape closes the open list first.
        if (document.querySelector('[role=listbox]') === null) close();
      }}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            disabled={backup === null}
            onClick={() => {
              void use();
            }}
          >
            {en.models.use}
          </Button>
          <Button onClick={close}>{en.models.keep}</Button>
        </>
      }
    >
      <div className="models-dialog">
        <p className="ty-small inbox-soft">{whoMay(work)}</p>
        <RadioGroup
          label={en.models.model}
          value={model}
          options={allowed.map((one) => ({
            value: one.id,
            label: one.name,
            note: noteOf(one, work),
          }))}
          onChange={(value: string) => {
            setModel(value);
            setWrong(null);
          }}
        />
        {refused.length > 0 && (
          <div>
            <h3 className="models-legend">{en.models.mayNot}</h3>
            <ul className="models-refused">
              {refused.map((one) => (
                <li key={one.id}>
                  <p className="ty-ui">{one.name}</p>
                  <p className="ty-small inbox-soft">{whyNot(one, name)}</p>
                </li>
              ))}
            </ul>
          </div>
        )}
        {backup === null ? (
          <p className="ty-small inbox-soft">{en.models.noBackup}</p>
        ) : (
          <Select
            label={en.models.backup}
            hint={en.models.backupText}
            value={backup}
            options={others.map((one) => ({ value: one.id, label: one.name }))}
            onChange={(value: string) => {
              setTaken(value);
              setWrong(null);
            }}
          />
        )}
        {wrong !== null && (
          <p role="alert" className="ty-small models-wrong">
            {wrong}
          </p>
        )}
      </div>
    </Dialog>
  );
}

function whoMay({ personalData, options }: KindOfWork): string {
  if (personalData) return en.models.personal;
  if (options.every((one) => one.refused === null)) return en.models.notPersonal;
  const isOneOutside = options.some((one) => !one.hostedInEu && one.refused === null);
  return isOneOutside ? en.models.notPersonalNotAll : en.models.notPersonalAtAll;
}

function noteOf(option: ModelOption, work: KindOfWork): string {
  const { id, cost, wouldCost, provider, hostedInEu } = option;
  if (id === work.model) return en.models.inUse(amountsOf(cost));
  const place = `${en.models.place(provider, hostedInEu)}.`;
  return wouldCost ? `${place} ${en.models.wouldCost(amountsOf([wouldCost]))}` : place;
}

function whyNot({ refused, hostedInEu }: ModelOption, name: string): string {
  if (refused === 'currency') return en.models.otherCurrency(name);
  return hostedInEu ? en.models.notAllowed : en.models.outside;
}
