import type { ReactNode } from 'react';

import { en } from '../messages/en';
import { Banner, EmptyState, PageHeader } from '../ui';
import { useConnection } from './connection';

const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' });

/** One page in the shell: its header, what is wrong with the connection, and what it shows. */
export function Page({ title, children }: { title: string; children: ReactNode }) {
  const { lostSince, tryAgain } = useConnection();
  return (
    <main className="go-panel go-screen">
      <PageHeader title={title} />
      {lostSince && (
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
