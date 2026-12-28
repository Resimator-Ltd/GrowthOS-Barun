import { type ReactNode, useEffect, useRef } from 'react';

import { en } from '../messages/en';
import { Banner, EmptyState, PageHeader } from '../ui';
import { useConnection } from './connection';

const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });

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

  // The banner goes when the server is back. Whoever was on its button goes on in the page.
  const lost = lostSince !== null;
  const inBanner = useRef(false);
  useEffect(() => {
    if (!lost && inBanner.current) page.current?.focus();
    inBanner.current = false;
  }, [lost]);

  return (
    <main
      ref={page}
      className="go-panel go-screen"
      tabIndex={-1}
      aria-label={title}
      aria-busy={busy}
    >
      <PageHeader
        title={title}
        {...(note !== undefined && { note })}
        {...(back && { back: back.label, onBack: back.onBack })}
        actions={actions}
      />
      {lostSince && !ownProblem && (
        <div
          className="go-section"
          onFocus={() => {
            inBanner.current = true;
          }}
          onBlur={() => {
            inBanner.current = false;
          }}
        >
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
