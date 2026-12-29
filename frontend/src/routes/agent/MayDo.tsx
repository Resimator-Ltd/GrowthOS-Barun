import { useState } from 'react';

import type { PermissionLevel } from '../../api/agents';
import type { NotDone } from '../../api/tell';
import { en } from '../../messages/en';
import { useCarefulClose } from '../../shell/page-parts';
import { Banner, Button, Dialog, RadioGroup } from '../../ui';

const levels = ['suggest', 'ask', 'report', 'act'] as const satisfies PermissionLevel[];

/** Changes what an agent may do alone (R2-Agent-Permission). Choosing changes nothing until it is
 * saved. */
export function MayDo(props: {
  name: string;
  now: PermissionLevel;
  busy: boolean;
  onSave: (level: PermissionLevel) => Promise<NotDone | null>;
  onClose: () => void;
}) {
  const { name, now, busy, onSave, onClose } = props;
  const [level, setLevel] = useState<PermissionLevel>(now);
  const [wrong, setWrong] = useState<NotDone | null>(null);
  const close = useCarefulClose(busy, onClose);
  return (
    <Dialog
      open
      title={en.agent.doAlone(name)}
      onClose={close}
      actions={
        <>
          <Button
            variant="brand"
            busy={busy}
            onClick={() => {
              setWrong(null);
              void onSave(level).then(setWrong);
            }}
          >
            {en.agent.saveLimits}
          </Button>
          <Button onClick={close}>{en.agent.keepLevel}</Button>
        </>
      }
    >
      <RadioGroup
        label={en.agent.level}
        value={level}
        options={levels.map((value) => ({
          value,
          label: en.agent.levels[value],
          note: en.agent.itDoes[value],
        }))}
        onChange={(next) => {
          setLevel(next as PermissionLevel);
        }}
      />
      <p className="ty-small inbox-soft">{en.agent.alwaysAll}</p>
      {wrong && (
        <Banner title={wrong.certain ? en.agent.notSaved : en.agent.maybeNotSaved} tone="act">
          {wrong.text}
        </Banner>
      )}
    </Dialog>
  );
}
