import { useQuery } from '@tanstack/react-query';
import { Outlet, useLocation, useNavigate } from '@tanstack/react-router';
import { useEffect, useMemo } from 'react';

import { inboxQuery } from '../api/inbox';
import { isSignedOut, settingsQuery } from '../api/settings';
import { en } from '../messages/en';
import { PageHeader, Sidebar, Skeleton } from '../ui';
import { ASK_EVERY, type Connection, ConnectionContext } from './connection';
import { Commands } from './command/Commands';
import { useLiveEvents } from './live';
import { LookContext, useLook } from './look';
import { menu, pageAt, pages, settings } from './menu';
import { useSinglePresses } from './page-parts';
import { StopProvider } from './stop';
import './shell.css';

/** The menu, and the page beside it. It stays the same one while pages load and change. */
export function Shell() {
  const page = usePage();
  const navigate = useNavigate();
  const { data, dataUpdatedAt, error, refetch } = useQuery({
    ...settingsQuery,
    refetchInterval: ASK_EVERY,
  });
  const { night, look, change, choose, failed } = useLook(data);
  const choice = useMemo(() => ({ look, choose }), [look, choose]);
  // Nobody is asked for the count before it is known who is here.
  const { data: inbox } = useQuery({
    ...inboxQuery,
    enabled: data !== undefined,
    refetchInterval: ASK_EVERY,
  });
  useLiveEvents(data !== undefined);
  const waiting = inbox?.open.length ?? 0;
  const onlyOnce = useSinglePresses();

  // The last thing that was asked of the server decides, whether it was a question or a change.
  const problem = error ?? (failed && failed.at >= dataUpdatedAt ? failed.error : null);
  const lost = problem !== null;
  const connection = useMemo<Connection>(
    () => ({
      lostSince: lost ? new Date(dataUpdatedAt) : null,
      tryAgain: () => {
        void refetch();
      },
    }),
    [lost, dataUpdatedAt, refetch],
  );

  const signedOut = isSignedOut(problem);
  useEffect(() => {
    if (signedOut) void navigate({ to: '/sign-in' });
  }, [signedOut, navigate]);
  useEffect(() => {
    document.title = en.tab(page.title);
  }, [page]);

  return (
    <div className="go shell" data-theme={night ? 'dark' : undefined} onClickCapture={onlyOnce}>
      <Sidebar
        items={menu.map(({ id, icon, label }) => ({
          id,
          icon,
          label,
          ...(id === 'inbox' && waiting > 0 && { count: waiting }),
        }))}
        foot={[
          night
            ? { id: 'mode', icon: 'day', label: en.menu.day }
            : { id: 'mode', icon: 'night', label: en.menu.night },
          { id: settings.id, icon: settings.icon, label: settings.label },
        ]}
        current={page.id}
        onGo={(id) => {
          if (id === 'mode') change();
          const next = pages.find((item) => item.id === id);
          if (next) void navigate({ to: next.path });
        }}
      />
      <ConnectionContext.Provider value={connection}>
        <LookContext.Provider value={choice}>
          <StopProvider>
            <Outlet />
            {data !== undefined && <Commands waiting={waiting} night={night} onLook={change} />}
          </StopProvider>
        </LookContext.Provider>
      </ConnectionContext.Provider>
    </div>
  );
}

/** Stands there while the server has not said yet who is here (R1-Overview-Loading). */
export function PageLoading() {
  const { title } = usePage();
  return (
    <main className="go-panel go-screen" aria-busy>
      <PageHeader title={title} />
      <div className="go-section">
        <Skeleton />
      </div>
    </main>
  );
}

function usePage() {
  return pageAt(useLocation({ select: (location) => location.pathname }));
}
