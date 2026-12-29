import { type MouseEvent, useEffect, useRef, useState } from 'react';

/** How long a toast stays. The same Undo stands on the page itself. */
const TOAST_FOR = 10_000;

/** The time, for "today" and for how long an answer can be undone. */
export function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => {
      setNow(new Date());
    }, 5000);
    return () => {
      clearInterval(timer);
    };
  }, []);
  return now;
}

/** Something that is said for a moment. */
export function useToast<What>() {
  const [toast, setToast] = useState<What | null>(null);
  useEffect(() => {
    if (toast === null) return;
    const timer = setTimeout(() => {
      setToast(null);
    }, TOAST_FOR);
    return () => {
      clearTimeout(timer);
    };
  }, [toast]);
  return [toast, setToast] as const;
}

/** Where whoever works by keyboard goes on when what they pressed is gone: there, or at the page. */
export function goOnAt(part: HTMLElement | null | undefined) {
  (part ?? document.querySelector('main'))?.focus();
}

/** Whether nobody has gone on to something else while the server was asked. */
export function waitsForUs(): boolean {
  const { activeElement } = document;
  return activeElement === document.body || activeElement === document.querySelector('main');
}

/** "Try again" goes when the page has loaded after all, by a press or by itself. */
export function useFocusAfterFailure(failed: boolean) {
  const before = useRef(false);
  useEffect(() => {
    if (before.current && !failed && document.activeElement === document.body) goOnAt(null);
    before.current = failed;
  }, [failed]);
}

/** What a page knows from one question to the server. */
interface Known {
  data: unknown;
  dataUpdatedAt: number;
  error: unknown;
  errorUpdateCount: number;
  refetch: () => unknown;
}

/** How old the things on the page are. */
export interface OldNews {
  /** The server did not answer about a part of it. */
  lost: boolean;
  /** From when that part is, or null when it never came. */
  since: Date | null;
  /** From when the oldest part is that came. */
  asOf: Date | null;
  tryAgain: () => void;
}

export function oldNews(...known: Known[]): OldNews {
  // The library forgets the error of a part that never came while it asks for it again.
  const old = known.filter((one) => (one.data ? one.error !== null : one.errorUpdateCount > 0));
  const times = old.map((one) => (one.data ? one.dataUpdatedAt : null));
  const came = known.filter(({ data }) => data !== undefined).map((one) => one.dataUpdatedAt);
  return {
    lost: old.length > 0,
    since:
      old.length === 0 || times.includes(null) ? null : new Date(Math.min(...times.map(Number))),
    asOf: came.length === 0 ? null : new Date(Math.min(...came)),
    tryAgain: () => {
      for (const one of old.length > 0 ? old : known) void one.refetch();
    },
  };
}

/** So old may a figure be without a word (R-17). It gets older while the computer sleeps, or behind another
 * window, and then no question to the server has failed. */
const FRESH = 15 * 60_000;

/** From when the page is, once that is too long ago. */
export function useAge(asOf: Date | null | undefined): Date | null {
  const now = useNow();
  return asOf && Number(now) - Number(asOf) > FRESH ? asOf : null;
}

/** In this time, in milliseconds, nobody has read what is new on the page. */
const UNREAD = 500;
/** How far apart two taps of one finger land, in pixels. Two buttons are further apart. */
const SAME_PLACE = 40;

/** Takes away the second half of a double click, and what comes after it. By then something else can
 * stand in that place, such as the next question, or the Undo of an answer. */
export function useSinglePresses() {
  const last = useRef({ time: -Infinity, x: 0, y: 0 });
  return (event: MouseEvent) => {
    // A press by keyboard has no place. A box and its label stay what they are, and so does the menu.
    if (event.detail === 0 || !(event.target instanceof Element)) return;
    if (event.target.closest('input, label, nav')) return;
    const { time, x, y } = last.current;
    const now = performance.now();
    last.current = { time: now, x: event.clientX, y: event.clientY };
    const near = Math.hypot(event.clientX - x, event.clientY - y) < SAME_PLACE;
    if (now - time < UNREAD && near) {
      event.stopPropagation();
      event.preventDefault();
    }
  };
}

/** Closes a dialog, but not by the second half of the double click that opened it, and not while the server
 * is asked: then nobody would hear that it was not done. */
export function useCarefulClose(busy: boolean, onClose: () => void): () => void {
  const opened = useRef(Infinity);
  useEffect(() => {
    opened.current = performance.now();
  }, []);
  // The dialog keeps the first function that it was given, so that one has to look here.
  const latest = useRef({ busy, onClose });
  useEffect(() => {
    latest.current = { busy, onClose };
  }, [busy, onClose]);
  return () => {
    const isRead = performance.now() - opened.current > UNREAD;
    if (!latest.current.busy && isRead) latest.current.onClose();
  };
}

/** Whether a part of the page has stood still long enough to be read. `order` names what stands there.
 * The server can put a question under a finger that is already on its way. */
export function useStoodStill(order: string): () => boolean {
  const last = useRef({ order: '', time: Infinity });
  useEffect(() => {
    if (last.current.order !== order || last.current.time === Infinity) {
      last.current = { order, time: performance.now() };
    }
  }, [order]);
  return () => performance.now() - last.current.time > UNREAD;
}
