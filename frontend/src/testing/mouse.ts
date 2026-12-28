import { fireEvent } from '@testing-library/react';

/** A click of a mouse at one place, whatever is there by then. A press by keyboard has no place. */
export function mouse(what: Element | null | undefined, place: [number, number] = [700, 300]) {
  if (!what) throw new Error('nothing there to press');
  fireEvent.click(what, { detail: 1, clientX: place[0], clientY: place[1] });
}
