import { type ChangeEvent, type RefObject } from 'react';

import { en } from '../../messages/en';
import { Field } from '../../ui';

/** Where the owner pastes a key. What is typed is hidden, and no browser is asked to keep it (R-19). */
export function KeyField(props: {
  place: RefObject<HTMLDivElement>;
  value: string;
  wrong: string | undefined;
  onChange: (key: string) => void;
}) {
  const { place, value, wrong, onChange } = props;
  return (
    <div ref={place}>
      <Field
        label={en.access.key}
        type="password"
        autoComplete="off"
        placeholder={en.access.pasteKey}
        hint={en.access.keyHint}
        value={value}
        {...(wrong !== undefined && { error: wrong })}
        onChange={(event: ChangeEvent<HTMLInputElement>) => {
          onChange(event.target.value);
        }}
      />
    </div>
  );
}
