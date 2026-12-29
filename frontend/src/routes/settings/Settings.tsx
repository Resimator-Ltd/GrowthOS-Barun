import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';

import { ask } from '../../api/ask';
import { api } from '../../api/client';
import { isSignedOut, settingsQuery } from '../../api/settings';
import { allStand, isStopping, stopQuery } from '../../api/stop';
import { en } from '../../messages/en';
import { ASK_EVERY, useConnection } from '../../shell/connection';
import { useLookChoice } from '../../shell/look';
import { Page } from '../../shell/Page';
import { oldNews } from '../../shell/page-parts';
import { useStop } from '../../shell/stop';
import { Button, ListRow, RadioGroup, Section, Select } from '../../ui';
import { StopDialog } from './StopDialog';
import { StopNow } from './StopNow';
import './settings.css';

/** How often it asks while the agents are stopping. */
const WATCH_EVERY = 1000;

/** The look, the language, and the button that stops every agent (R8-Settings). */
export function Settings() {
  const { lostSince, tryAgain } = useConnection();
  const known = useQuery({
    ...stopQuery,
    refetchInterval: ({ state }) =>
      state.data && isStopping(state.data) ? WATCH_EVERY : ASK_EVERY,
  });
  const { data, dataUpdatedAt, error, refetch } = known;
  const old = oldNews(known);
  // Also while it asks again.
  const unknown = !data && old !== null;
  const { sending, press: stop, start, startFailedAt } = useStop();
  const [asking, setAsking] = useState(false);

  const lost = error !== null || lostSince !== null;
  // A start without an answer may have arrived. Until the server says more, nobody knows who works.
  const startUnsure = start.isError && dataUpdatedAt < startFailedAt;
  const stopping = data !== undefined && isStopping(data);
  // Only what the server says now takes the button away. An older answer does not (R-09), except
  // while the agents stop, as in R8-Stop-Offline.
  const allHeld = data !== undefined && allStand(data) && (stopping || (!lost && !start.isPending));

  const askAgain = () => {
    tryAgain();
    void refetch();
  };
  const signedOut = isSignedOut(error);
  useEffect(() => {
    if (signedOut) tryAgain();
  }, [signedOut, tryAgain]);

  // Whoever comes back later does not need to hear about a start that failed then. One that nobody
  // knows about still counts.
  const forget = useRef<(() => void) | null>(null);
  useEffect(() => {
    forget.current = start.isError && !startUnsure ? start.reset : null;
  });
  useEffect(() => () => forget.current?.(), []);

  function press() {
    setAsking(false);
    stop();
  }

  return (
    <Page
      title={en.menu.settings}
      note={en.settings.note}
      // The state of the stop says it itself then.
      ownProblem={(lost && stopping) || unknown}
      old={old}
    >
      <div className="go-withside settings-page">
        <div>
          <StopNow
            state={data}
            sending={sending}
            unknown={unknown}
            startUnsure={startUnsure}
            lost={lost}
            onAskAgain={askAgain}
          />
          <Look />
          <Company />
        </div>
        <div className="settings-side">
          <Device />
          <div className="go-section settings-stop">
            <div className="go-two go-shead">
              <h2>{en.stop.title}</h2>
            </div>
            <p className="ty-ui">{en.stop.text}</p>
            <Button
              variant="danger"
              icon="close"
              disabled={sending || allHeld}
              onClick={() => {
                setAsking(true);
              }}
            >
              {allHeld && !sending && !stopping ? en.stop.allStopped : en.stop.button}
            </Button>
            <p className="ty-small inbox-soft settings-command">{en.stop.command}</p>
          </div>
        </div>
      </div>
      {asking && (
        <StopDialog
          agents={data?.of ?? 0}
          onStop={press}
          onKeep={() => {
            setAsking(false);
          }}
        />
      )}
    </Page>
  );
}

function Look() {
  const { look, choose } = useLookChoice();
  return (
    <Section title={en.settings.look}>
      <div className="settings-look">
        <RadioGroup
          label={en.settings.dayOrNight}
          options={[
            { value: 'day', label: en.settings.day },
            { value: 'night', label: en.settings.night },
            { value: 'auto', label: en.settings.auto, note: en.settings.autoNote },
          ]}
          value={look}
          onChange={(value) => {
            if (value === 'day' || value === 'night' || value === 'auto') choose(value);
          }}
        />
        <Select
          label={en.settings.language}
          options={[{ value: 'en', label: en.settings.english }]}
          value="en"
          hint={en.settings.languageNote}
        />
      </div>
    </Section>
  );
}

const company = [
  { icon: 'people', title: en.settings.agents, note: en.settings.agentsNote, to: '/agents' },
  {
    icon: 'watch',
    title: en.settings.performance,
    note: en.settings.performanceNote,
    to: '/agents/performance',
  },
  { icon: 'list', title: en.settings.models, note: en.settings.modelsNote, to: '/agents/models' },
  { icon: 'key', title: en.settings.access, note: en.settings.accessNote, to: '/access' },
  {
    icon: 'private',
    title: en.settings.private,
    note: en.settings.privateNote,
    to: '/private/settings',
  },
];

function Company() {
  const navigate = useNavigate();
  return (
    <Section title={en.settings.company}>
      <div className="settings-rows">
        {company.map(({ icon, title, note, to }) => (
          <div key={to}>
            <ListRow
              icon={icon}
              title={title}
              note={note}
              onClick={() => {
                void navigate({ to });
              }}
            />
          </div>
        ))}
      </div>
    </Section>
  );
}

function Device() {
  const { data } = useQuery(settingsQuery);
  // Whoever leaves would not hear whether the stop holds.
  const { sending } = useStop();
  const navigate = useNavigate();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(0);
  const button = useRef<HTMLDivElement>(null);

  // A button that waits loses the focus, so it gets it back.
  useEffect(() => {
    if (failed > 0) button.current?.querySelector('button')?.focus();
  }, [failed]);

  async function signOut() {
    setBusy(true);
    const { failure } = await ask(api.DELETE('/api/v1/auth/session'));
    // Whoever is not signed in any more is where they wanted to be.
    if (failure === null || failure === 'not-signed-in') {
      await navigate({ to: '/sign-in' });
      return;
    }
    setBusy(false);
    setFailed((count) => count + 1);
  }

  return (
    <div className="go-section settings-device">
      <div className="go-two go-shead">
        <h2>{en.settings.device}</h2>
      </div>
      {data && <p className="ty-small settings-email">{en.settings.signedInAs(data.email)}</p>}
      <div ref={button}>
        <Button
          size="sm"
          busy={busy}
          disabled={sending}
          onClick={() => {
            void signOut();
          }}
        >
          {en.settings.signOut}
        </Button>
      </div>
      {failed > 0 && !busy && (
        <p role="alert" className="ty-small settings-wrong">
          {en.settings.stillSignedIn}
        </p>
      )}
    </div>
  );
}
