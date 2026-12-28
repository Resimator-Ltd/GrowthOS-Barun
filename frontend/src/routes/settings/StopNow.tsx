import { held, isStopping, type StopState } from '../../api/stop';
import { en } from '../../messages/en';
import { Banner, GoalBar, Loader, Section } from '../../ui';
import { StartAgain } from './StartAgain';
import { since } from './when';

/** How far the stop is: nothing at all, or what stands above the settings. */
export function StopNow(props: {
  state: StopState | undefined;
  /** The owner pressed, and the server did not say yet that it got it. */
  sending: boolean;
  /** The server gave no answer yet about the agents, and it should have. */
  unknown: boolean;
  /** A start got no answer, so nobody knows who works. */
  startUnsure: boolean;
  lost: boolean;
  onAskAgain: () => void;
}) {
  const { state, sending, unknown, startUnsure, lost, onAskAgain } = props;
  if (sending) return <Stopping stopped={state?.stopped ?? 0} of={state?.of ?? 0} />;
  if (unknown) {
    return (
      <Section>
        <Banner
          title={en.errors.connectionLost}
          tone="offline"
          action={en.errors.tryAgain}
          onAction={onAskAgain}
        >
          {en.stop.unknown}
        </Banner>
      </Section>
    );
  }
  if (!state || state.stoppedAt === null) return null;
  const { still, agents } = held(state);
  if (isStopping(state)) {
    if (!lost) return <Stopping stopped={state.stopped} of={agents} />;
    return (
      <>
        <Section>
          <Banner
            title={en.stop.lost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={onAskAgain}
          >
            {en.stop.lostText(
              String(state.stopped),
              String(agents),
              String(agents - state.stopped),
            )}
          </Banner>
        </Section>
        <StartAgain state={state} lost />
      </>
    );
  }
  const when = since(state.stoppedAt, new Date());
  const all = still.length === state.teams.length;
  const count = state.of > 1 ? en.stop.allOf(String(state.of)) : en.stop.allStopped;
  return (
    <>
      {!startUnsure && (
        <Section>
          <Banner
            title={all ? count : en.stop.someOf(String(state.stopped), String(state.of))}
            tone="act"
          >
            {all ? en.stop.stoppedText(when) : en.stop.someText(when)}
          </Banner>
        </Section>
      )}
      {still.length > 0 && (
        <StartAgain state={state} lost={lost || startUnsure} unsure={startUnsure} />
      )}
    </>
  );
}

function Stopping({ stopped, of }: { stopped: number; of: number }) {
  return (
    <Section title={en.stop.stopping}>
      {of > 0 && <GoalBar text={en.stop.agentsStopped} now={stopped} target={of} />}
      <div className="settings-loader">
        <Loader>{en.stop.wait}</Loader>
      </div>
      <p className="ty-small settings-soft">{en.stop.stoppingText}</p>
    </Section>
  );
}
