import { useQuery } from '@tanstack/react-query';
import { Outlet, useLocation, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useEffect, useMemo } from 'react';

import { isSignedOut, settingsQuery, useChangeLook } from '../api/settings';
import { en } from '../messages/en';
import { PageHeader, Sidebar, Skeleton } from '../ui';
import { type Connection, ConnectionContext } from './connection';
import { useNight } from './look';
import { menu, pageAt, settings } from './menu';
import './shell.css';

/** How often the page asks whether the server is still there. */
const ASK_EVERY = 30_000;

/** The menu and the page beside it, for the signed in owner. */
export function Shell() {
  const { data, dataUpdatedAt, error, refetch } = useQuery({
    ...settingsQuery,
    refetchInterval: ASK_EVERY,
  });
  const { mutate, isError: notKept, error: notKeptError, reset } = useChangeLook();
  const night = useNight(data?.look ?? 'day');
  const navigate = useNavigate();

  const signedOut = isSignedOut(error) || isSignedOut(notKeptError);
  useEffect(() => {
    if (signedOut) void navigate({ to: '/sign-in' });
  }, [signedOut, navigate]);

  const lost = error !== null || notKept;
  const connection = useMemo<Connection>(
    () => ({
      lostSince: lost ? new Date(dataUpdatedAt) : null,
      tryAgain: () => {
        reset();
        void refetch();
      },
    }),
    [lost, dataUpdatedAt, reset, refetch],
  );

  return (
    <Around
      night={night}
      onSwitch={() => {
        mutate(night ? 'day' : 'night');
      }}
    >
      <ConnectionContext.Provider value={connection}>
        <Outlet />
      </ConnectionContext.Provider>
    </Around>
  );
}

/** Stands there while the server has not said yet who is here (R1-Overview-Loading). */
export function ShellLoading() {
  const { title } = usePage();
  return (
    <Around night={false}>
      <main className="go-panel go-screen" aria-busy>
        <PageHeader title={title} />
        <div className="go-section">
          <Skeleton />
        </div>
      </main>
    </Around>
  );
}

function usePage() {
  return pageAt(useLocation({ select: (location) => location.pathname }));
}

interface AroundProps {
  night: boolean;
  onSwitch?: () => void;
  children: ReactNode;
}

function Around({ night, onSwitch, children }: AroundProps) {
  const page = usePage();
  const navigate = useNavigate();
  useEffect(() => {
    document.title = `${page.title} | Growth OS`;
  }, [page]);
  return (
    <div className="go shell" data-theme={night ? 'dark' : undefined}>
      <Sidebar
        items={menu.map(({ id, icon, label }) => ({ id, icon, label }))}
        foot={[
          night
            ? { id: 'mode', icon: 'day', label: en.menu.day }
            : { id: 'mode', icon: 'night', label: en.menu.night },
          { id: settings.id, icon: settings.icon, label: settings.label },
        ]}
        current={page.id}
        onGo={(id) => {
          if (id === 'mode') {
            onSwitch?.();
            return;
          }
          const next = [...menu, settings].find((item) => item.id === id);
          if (next) void navigate({ to: next.path });
        }}
      />
      {children}
    </div>
  );
}
