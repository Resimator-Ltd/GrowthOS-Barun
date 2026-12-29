import { useQuery } from '@tanstack/react-query';
import { type KeyboardEvent, useEffect, useId, useRef, useState } from 'react';

import { chartQuery } from '../../api/agents';
import { mapQuery } from '../../api/map';
import { isSignedOut } from '../../api/settings';
import { en } from '../../messages/en';
import { Face, Icon, Kbd } from '../../ui';
import { useConnection } from '../connection';
import './command.css';
import { type Command, commandsOf, find } from './commands';

/** The command menu (R8-Command), with the look of the design system. That one offers to call and to ask,
 * which come later, and takes two agents with one name for the same. */
export function CommandMenu(props: {
  waiting: number;
  night: boolean;
  onPick: (command: Command) => void;
  onClose: () => void;
}) {
  const { waiting, night, onPick, onClose } = props;
  const map = useQuery(mapQuery);
  const chart = useQuery(chartQuery);
  const [letters, setLetters] = useState('');
  const [at, setAt] = useState(0);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const id = useId();
  const found = find(commandsOf(waiting, night, map.data, chart.data), letters);
  // What was there can go while the menu is open.
  const chosen = Math.min(at, found.length - 1);

  useEffect(() => {
    field.current?.focus();
  }, []);
  useEffect(() => {
    list.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' });
  }, [chosen, letters]);

  function press(event: KeyboardEvent) {
    // While a letter is put together, the keys belong to that.
    if (event.nativeEvent.isComposing) return;
    const picked = found[chosen];
    if (event.key === 'ArrowDown') setAt(Math.min(chosen + 1, found.length - 1));
    else if (event.key === 'ArrowUp') setAt(Math.max(chosen - 1, 0));
    else if (event.key === 'Escape') onClose();
    else if (event.key === 'Enter' && picked && !event.repeat) onPick(picked);
    // Nothing else in here takes the keyboard, and what is behind waits.
    else if (event.key !== 'Tab' && event.key !== 'Enter') return;
    event.preventDefault();
  }

  // Whoever is not signed in any more is led to sign in by the shell, as soon as it asks.
  const { tryAgain } = useConnection();
  const signedOut = isSignedOut(map.error) || isSignedOut(chart.error);
  useEffect(() => {
    if (signedOut) tryAgain();
  }, [signedOut, tryAgain]);

  const missing = [map, chart].some(({ data, isError }) => data === undefined && isError);
  const loading = [map, chart].some(({ data }) => data === undefined);
  const said = missing
    ? en.command.missing
    : loading
      ? en.command.loading
      : found.length === 0 && en.command.nothing;
  return (
    <div
      className="go-scrim command-scrim"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
        // The keyboard stays in the field.
        if (event.target !== field.current) event.preventDefault();
      }}
    >
      <div className="go-cmd" role="dialog" aria-modal="true" aria-label={en.command.title}>
        <div className="go-cmdin">
          <Icon name="search" />
          <input
            ref={field}
            type="text"
            role="combobox"
            aria-label={en.command.title}
            aria-expanded={found.length > 0}
            aria-controls={`${id}list`}
            aria-autocomplete="list"
            {...(found.length > 0 && { 'aria-activedescendant': `${id}${String(chosen)}` })}
            autoComplete="off"
            placeholder={en.command.placeholder}
            value={letters}
            onChange={(event) => {
              setLetters(event.target.value);
              setAt(0);
            }}
            onKeyDown={press}
          />
          <Kbd>{en.command.escape}</Kbd>
        </div>
        <ul ref={list} id={`${id}list`} role="listbox" aria-label={en.command.title}>
          {found.map((command, place) => (
            <li
              key={command.key}
              id={`${id}${String(place)}`}
              role="option"
              aria-selected={place === chosen}
              className={place === chosen ? 'go-at' : undefined}
              onMouseMove={() => {
                setAt(place);
              }}
              onClick={() => {
                onPick(command);
              }}
            >
              {command.icon === undefined ? (
                <Face name={command.label} size="sm" {...(command.face && { src: command.face })} />
              ) : (
                <Icon name={command.icon} />
              )}
              <span>{command.label}</span>
              <em>{command.note}</em>
            </li>
          ))}
        </ul>
        <p role="status" className="ty-small command-said">
          {said}
        </p>
      </div>
    </div>
  );
}
