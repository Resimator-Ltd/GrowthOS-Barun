import { act } from '@testing-library/react';
import { vi } from 'vitest';

/** Stands in for the live events, which the test browser does not have. */
export class FakeEvents extends EventTarget {
  static readonly CONNECTING = 0;
  static readonly OPEN = 1;
  static readonly CLOSED = 2;
  static opened: FakeEvents[] = [];
  readyState = FakeEvents.CONNECTING;

  constructor(readonly url: string) {
    super();
    FakeEvents.opened.push(this);
  }

  close() {
    this.readyState = FakeEvents.CLOSED;
  }

  /** The server answers, or says something. */
  says(
    name:
      | 'open'
      | 'question.created'
      | 'question.answered'
      | 'task.step'
      | 'talk.line'
      | 'agent.state'
      | 'stop.changed',
  ) {
    if (this.readyState === FakeEvents.CLOSED) throw new Error('nobody hears a closed stream');
    if (name === 'open') this.readyState = FakeEvents.OPEN;
    act(() => {
      this.dispatchEvent(new Event(name));
    });
  }

  /** The stream breaks. The browser tries again by itself, unless the server refused it. */
  breaks(refused = false) {
    this.readyState = refused ? FakeEvents.CLOSED : FakeEvents.CONNECTING;
    act(() => {
      this.dispatchEvent(new Event('error'));
    });
  }

  /** The streams that are not closed. */
  static get live() {
    return FakeEvents.opened.filter(({ readyState }) => readyState !== FakeEvents.CLOSED);
  }

  /** Called before each test. */
  static install() {
    FakeEvents.opened = [];
    vi.stubGlobal('EventSource', FakeEvents);
  }
}

/** The page is put behind another one, or comes back. */
export function show(visible: boolean) {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(visible ? 'visible' : 'hidden');
  act(() => {
    document.dispatchEvent(new Event('visibilitychange'));
  });
}
