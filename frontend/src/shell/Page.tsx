import { useLocation, useNavigate, useRouter } from '@tanstack/react-router';
import { type ReactNode, useEffect, useRef } from 'react';

import { en } from '../messages/en';
import { BackLink, Banner, Button, EmptyState, Icon, PageHeader } from '../ui';
import { useConnection } from './connection';
import { type OldNews, useAge } from './page-parts';
import { useStop } from './stop';
import { timeOf } from './when';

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
  /** Stands before the title, as on the page of an industry. */
  icon?: string;
  note?: string;
  actions?: ReactNode;
  /** The page that this one hangs under. */
  back?: { label: string; onBack: () => void };
  busy?: boolean;
  /** The page says itself that the server is away, so the banner would say it twice. */
  ownProblem?: boolean;
  /** How old the things on the page are. They can be old although the server answers other questions. */
  old?: OldNews;
  children: ReactNode;
}) {
  const { title, icon, note, actions, back, busy, ownProblem, old, children } = props;
  const { lostSince, tryAgain } = useConnection();
  const page = useRef<HTMLElement>(null);
  const lost = lostSince !== null || old?.lost === true;
  const age = useAge(old?.asOf);
  // The oldest part speaks for the page. One that never came has no time.
  const times = [lostSince, old?.since].filter((time) => time instanceof Date);
  const since = times.length === 0 ? null : new Date(Math.min(...times.map(Number)));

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
      {icon === undefined ? (
        <PageHeader
          title={title}
          {...(note !== undefined && { note })}
          {...(back && { back: back.label, onBack: back.onBack })}
          actions={actions}
        />
      ) : (
        // The header of the design system takes only words, and R2-Industry-Plain has an icon before them.
        <header className="go-page">
          <div>
            {back && <BackLink onClick={back.onBack}>{back.label}</BackLink>}
            <h1 className="page-icon">
              <Icon name={icon} size={26} />
              {title}
            </h1>
            {note !== undefined && <p>{note}</p>}
          </div>
        </header>
      )}
      <StopNotConfirmed />
      {lost && !ownProblem && (
        <div className="go-section">
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              if (lostSince) tryAgain();
              old?.tryAgain();
            }}
          >
            {since && en.errors.knownAt(timeOf(since))}
          </Banner>
        </div>
      )}
      {/* Nobody knows of a broken connection then, so nothing is said about one. */}
      {!lost && !ownProblem && age && (
        <div className="go-section">
          <Banner
            title={en.errors.knownAt(timeOf(age))}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              old?.tryAgain();
            }}
          />
        </div>
      )}
      {children}
    </main>
  );
}

/** The owner pressed the stop, and nobody knows whether it holds. That stands on every page (R-09). */
function StopNotConfirmed() {
  const { unsure, press, letBe } = useStop();
  const navigate = useNavigate();
  if (!unsure) return null;
  return (
    <div className="go-section">
      <Banner
        title={en.stop.notConfirmed}
        tone="act"
        action={en.errors.tryAgain}
        onAction={() => {
          press();
          // That page tells how far it is.
          void navigate({ to: '/settings' });
        }}
      >
        {en.stop.unsure}
      </Banner>
      <div className="stop-let-be">
        <Button size="sm" onClick={letBe}>
          {en.stop.hide}
        </Button>
      </div>
    </div>
  );
}

/** What a page of the menu shows until its phase (F5). */
export function NotBuilt(props: {
  title: string;
  icon: string;
  back?: { label: string; onBack: () => void };
}) {
  const { title, icon, back } = props;
  return (
    <Page title={title} {...(back && { back })}>
      <div className="go-section">
        <EmptyState title={en.pages.notBuiltTitle} icon={icon}>
          {en.pages.notBuiltText}
        </EmptyState>
      </div>
    </Page>
  );
}
