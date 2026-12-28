import { useQuery } from '@tanstack/react-query';
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from 'react';

import { useConnection } from './connection';
import { allStand, stopQuery, useStartTeam, useStopAll } from '../api/stop';

/** Keeps when the owner pressed a stop that the server did not confirm. It is kept in the browser, so
 * that nothing makes the owner forget it: no other page, no reload, no sign-in. */
const memory = 'stop-not-confirmed';
const changed = 'growthos:stop-not-confirmed';
/** Holds it when the browser keeps nothing more. */
let unsaved: string | null = null;

function keep(pressedAt: number | null) {
  unsaved = null;
  if (pressedAt === null) window.localStorage.removeItem(memory);
  else {
    try {
      window.localStorage.setItem(memory, String(pressedAt));
    } catch {
      unsaved = String(pressedAt);
    }
  }
  window.dispatchEvent(new Event(changed));
}

function follow(tell: () => void) {
  window.addEventListener(changed, tell);
  // For what happens in another tab.
  window.addEventListener('storage', tell);
  return () => {
    window.removeEventListener(changed, tell);
    window.removeEventListener('storage', tell);
  };
}

function readKept(): number | null {
  const kept = unsaved ?? window.localStorage.getItem(memory);
  // Something else may have written it. It still says that a stop was pressed.
  return kept === null ? null : Number(kept) || 0;
}

/** Asks the server until it says that every team stands still. Nothing less confirms the stop: another
 * one, from before or from another tab, may hold only some of them. */
function Watch({ pressedAt }: { pressedAt: number }) {
  const { data, dataUpdatedAt } = useQuery({ ...stopQuery, refetchInterval: 5000 });
  const holds = data !== undefined && dataUpdatedAt >= pressedAt && allStand(data);
  useEffect(() => {
    if (holds) keep(null);
  }, [holds]);
  return null;
}

interface Stop {
  /** The owner pressed, and the server did not say yet that it got it. */
  sending: boolean;
  /** The server gave no answer to the stop, so nobody knows. */
  unsure: boolean;
  press: () => void;
  /** The owner has read it. */
  letBe: () => void;
  start: ReturnType<typeof useStartTeam>;
  /** When a start failed the last time. */
  startFailedAt: number;
}

const StopContext = createContext<Stop | null>(null);

export function useStop(): Stop {
  const stop = useContext(StopContext);
  if (!stop) throw new Error('this page is not in the shell');
  return stop;
}

/** Holds the stop above the pages, so that it goes on when the owner opens another one. */
export function StopProvider({ children }: { children: ReactNode }) {
  const { tryAgain } = useConnection();
  const { mutate, isPending: sending } = useStopAll({
    onStopped: () => {
      keep(null);
      tryAgain();
    },
    // The shell finds out whether the server is away, or the owner is not signed in any more.
    onFailed: tryAgain,
  });
  const [startFailedAt, setStartFailedAt] = useState(0);
  const start = useStartTeam((at) => {
    setStartFailedAt(at);
    tryAgain();
  });
  const pressedAt = useSyncExternalStore(follow, readKept);

  const press = useCallback(() => {
    keep(Date.now());
    mutate();
  }, [mutate]);

  const value = useMemo(
    () => ({
      sending,
      unsure: pressedAt !== null && !sending,
      press,
      letBe: () => {
        keep(null);
      },
      start,
      startFailedAt,
    }),
    [sending, pressedAt, press, start, startFailedAt],
  );
  return (
    <StopContext.Provider value={value}>
      {pressedAt !== null && !sending && <Watch pressedAt={pressedAt} />}
      {children}
    </StopContext.Provider>
  );
}
