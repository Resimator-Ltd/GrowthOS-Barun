import { useLocation, useRouter } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef } from 'react';

import { en } from '../messages/en';
import { Banner, EmptyState, PageHeader } from '../ui';
import { useConnection } from './connection';

const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });

/** Where each app was opened, until somebody goes on from there. */
const opened = new WeakMap<object, string | null>();

/** Whether somebody came here from another page. The browser can also go back after a page was loaded
 * again, but then the keyboard begins at the menu. */
function useWasMoved(): boolean {
  const router = useRouter();
  const here = useLocation({ select: (location) => location.pathname });
  const first = opened.get(router);
  if (first === undefined) opened.set(router, here);
  else if (first !== here) opened.set(router, null);
  return first !== undefined && first !== here;
}

/** One page in the shell: its header, what is wrong with the connection, and what it shows. */
export function Page(props: {
  title: string;
  note?: string;
  actions?: ReactNode;
  /** The page that this one hangs under. */
  back?: { label: string; onBack: () => void };
  busy?: boolean;
  /** The page says itself that the server is away, so the banner would say it twice. */
  ownProblem?: boolean;
  children: ReactNode;
}) {
  const { title, note, actions, back, busy, ownProblem, children } = props;
  const { lostSince, tryAgain } = useConnection();
  const page = useRef<HTMLElement>(null);

  // What had the focus can go: a banner when the server is back, or a row that the server no longer
  // sends. Whoever was on it goes on in the page. So does whoever came here by a link in another page.
  const inside = useRef(useWasMoved());
  useEffect(() => {
    if (inside.current && document.activeElement === document.body) page.current?.focus();
    inside.current = page.current?.contains(document.activeElement) ?? false;
  });

  return (
    <main
      ref={page}
      className="go-panel go-screen"
      tabIndex={-1}
      aria-label={title}
      aria-busy={busy}
      onFocus={() => {
        inside.current = true;
      }}
      onBlur={() => {
        inside.current = false;
      }}
    >
      <PageHeader
        title={title}
        {...(note !== undefined && { note })}
        {...(back && { back: back.label, onBack: back.onBack })}
        actions={actions}
      />
      {lostSince && !ownProblem && (
        <div className="go-section">
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={tryAgain}
          >
            {en.errors.knownAt(clock.format(lostSince))}
          </Banner>
        </div>
      )}
      {children}
    </main>
  );
}

/** What a page of the menu shows until its phase (F5). */
export function NotBuilt({ title, icon }: { title: string; icon: string }) {
  return (
    <Page title={title}>
      <div className="go-section">
        <EmptyState title={en.pages.notBuiltTitle} icon={icon}>
          {en.pages.notBuiltText}
        </EmptyState>
      </div>
    </Page>
  );
}
