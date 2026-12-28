import { useEffect, useRef, useState } from 'react';

import { held, type StopState } from '../../api/stop';
import { en } from '../../messages/en';
import { useStop } from '../../shell/stop';
import { Button, ListRow, Section } from '../../ui';

/** As many as the frame shows before "Show". */
const FIRST = 4;

/** The teams that stand still, each with its own button (R8-Stopped). */
export function StartAgain(props: {
  state: StopState;
  /** Without the server nothing can be started. */
  lost: boolean;
  /** The last start got no answer, and the server said nothing since. */
  unsure?: boolean;
}) {
  const { state, lost, unsure } = props;
  const { start } = useStop();
  const [all, setAll] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const { still } = held(state);
  // One team alone is shown itself, not counted.
  const shown = all || still.length <= FIRST + 1 ? still : still.slice(0, FIRST);
  const rest = still.slice(shown.length);

  // The button that showed the others is gone, so the keyboard goes on at the first of them.
  useEffect(() => {
    if (all && list.current) [...list.current.querySelectorAll('button')][FIRST]?.focus();
  }, [all]);

  // A button that waits loses the focus, so it gets it back.
  const failed = start.isError ? start.variables.id : null;
  useEffect(() => {
    if (failed === null || !list.current) return;
    const row = [...list.current.children].find(
      (child) => child instanceof HTMLElement && child.dataset.team === failed,
    );
    row?.querySelector('button')?.focus();
  }, [failed]);

  function begin(id: string) {
    if (state.stoppedAt === null) return;
    start.mutate({ id, stoppedAt: state.stoppedAt });
  }

  return (
    <Section title={en.stop.oneByOne} note={lost ? en.stop.waiting : en.stop.byItself}>
      <div ref={list} className="settings-rows">
        {shown.map(({ id, name, agents }) => (
          <div key={id} data-team={id}>
            <ListRow
              icon="people"
              title={name}
              // Nobody knows whether it still stands still, when its start got no answer.
              {...(!(unsure && failed === id) && { note: en.stop.team(String(agents)) })}
              end={
                <Button
                  size="sm"
                  busy={start.isPending && start.variables.id === id}
                  disabled={lost || start.isPending}
                  aria-label={en.stop.startTeam(name)}
                  onClick={() => {
                    begin(id);
                  }}
                >
                  {en.stop.startAgain}
                </Button>
              }
            />
            {start.isError && start.variables.id === id && (
              <p role="alert" className="ty-small settings-wrong">
                {unsure ? en.stop.startUnsure : en.stop.notStarted}
              </p>
            )}
          </div>
        ))}
        {rest.length > 0 && (
          <div>
            <ListRow
              icon="people"
              title={en.stop.moreTeams(en.stop.numbers[rest.length - 2] ?? String(rest.length))}
              note={en.stop.team(String(rest.reduce((sum, { agents }) => sum + agents, 0)))}
              end={
                <Button
                  size="sm"
                  disabled={lost}
                  onClick={() => {
                    setAll(true);
                  }}
                >
                  {en.stop.show}
                </Button>
              }
            />
          </div>
        )}
      </div>
    </Section>
  );
}
