import { useQuery } from '@tanstack/react-query';
import { useLocation, useNavigate } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';

import { allStand, stopQuery } from '../../api/stop';
import { StopDialog } from '../../routes/settings/StopDialog';
import { useStop } from '../stop';
import { CommandMenu } from './CommandMenu';
import type { Command } from './commands';

/** Opens the command menu with Ctrl K or Cmd K, on every page, and does what is picked in it. */
export function Commands(props: { waiting: number; night: boolean; onLook: () => void }) {
  const { waiting, night, onLook } = props;
  const [open, setOpen] = useState<'menu' | 'stop' | null>(null);
  const navigate = useNavigate();
  const here = useLocation({ select: (location) => location.pathname });
  const { sending, press } = useStop();
  /** Where the keyboard was before. */
  const before = useRef<HTMLElement | null>(null);

  function close() {
    setOpen(null);
    before.current?.focus({ preventScroll: true });
  }

  const toggle = useRef<(() => void) | null>(null);
  useEffect(() => {
    toggle.current = () => {
      if (open === 'menu') close();
      // Something else asks for an answer.
      else if (document.querySelector('[role=dialog][aria-modal=true]') === null) {
        const { activeElement } = document;
        before.current = activeElement instanceof HTMLElement ? activeElement : null;
        setOpen('menu');
      }
    };
  });
  useEffect(() => {
    const listen = (event: globalThis.KeyboardEvent) => {
      const { key, ctrlKey, metaKey, shiftKey, altKey, repeat } = event;
      if (key.toLowerCase() !== 'k' || ctrlKey === metaKey || shiftKey || altKey) return;
      event.preventDefault();
      if (!repeat) toggle.current?.();
    };
    window.addEventListener('keydown', listen);
    return () => {
      window.removeEventListener('keydown', listen);
    };
  }, []);

  function goTo(to: string) {
    // The next page takes the keyboard when nothing else has it.
    if (to === here) close();
    else {
      setOpen(null);
      void navigate({ to });
    }
  }

  function pick({ to, does }: Command) {
    if (to !== undefined) goTo(to);
    else if (does === 'look') {
      onLook();
      close();
    } else {
      close();
      // That page tells how far it is.
      if (sending) goTo('/settings');
      else setOpen('stop');
    }
  }

  if (open === 'menu') {
    return <CommandMenu waiting={waiting} night={night} onPick={pick} onClose={close} />;
  }
  if (open === 'stop') {
    return (
      <StopQuestion
        onHeld={() => {
          goTo('/settings');
        }}
        onStop={() => {
          setOpen(null);
          press();
          // That page tells how far it is.
          void navigate({ to: '/settings' });
        }}
        onKeep={close}
      />
    );
  }
  return null;
}

/** The question of Settings. Only this asks for the state of the stop, so that no other page keeps an old
 * one (R-09). */
function StopQuestion(props: { onHeld: () => void; onStop: () => void; onKeep: () => void }) {
  const { onHeld, onStop, onKeep } = props;
  const { data, error } = useQuery(stopQuery);
  // When every agent stands still already, Settings says so.
  const isHeld = data !== undefined && error === null && allStand(data);
  const leave = useRef(onHeld);
  useEffect(() => {
    if (isHeld) leave.current();
  }, [isHeld]);
  return <StopDialog agents={data?.of ?? 0} onStop={onStop} onKeep={onKeep} />;
}
