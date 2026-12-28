import {
  createRootRoute,
  createRoute,
  createRouter,
  redirect,
  type RouterHistory,
  useLocation,
  useRouter,
} from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';

import { ask } from './api/ask';
import { api } from './api/client';
import { App } from './App';
import { en } from './messages/en';
import { Card } from './routes/sign-in/Card';
import { SignIn } from './routes/sign-in/SignIn';
import { Button } from './ui';

async function isSignedIn(): Promise<boolean> {
  const answer = await ask(api.GET('/api/v1/settings'));
  if (answer.failure === null) return true;
  if (answer.failure === 'not-signed-in') return false;
  throw new Error(`the server did not say who is here: ${answer.failure}`);
}

const root = createRootRoute({ errorComponent: ServerAway });

/** The page could not find out who is here. No frame shows this: see F36. */
function ServerAway() {
  const router = useRouter();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(0);
  const button = useRef<HTMLDivElement>(null);

  // As on the sign-in card: a button that waits loses the focus, so it gets it back.
  useEffect(() => {
    if (failed > 0) button.current?.querySelector('button')?.focus();
  }, [failed]);

  async function tryAgain() {
    setBusy(true);
    try {
      // Asked here first, because loading the page again would replace this card, focus and all.
      await isSignedIn();
      await router.invalidate();
    } catch {
      setBusy(false);
      setFailed((count) => count + 1);
    }
  }

  return (
    <Card title={en.errors.connectionLost}>
      <div ref={button} className="sign-in-button">
        <Button
          variant="brand"
          block
          busy={busy}
          onClick={() => {
            void tryAgain();
          }}
        >
          {en.errors.tryAgain}
        </Button>
      </div>
    </Card>
  );
}

const signIn = createRoute({
  getParentRoute: () => root,
  path: '/sign-in',
  beforeLoad: async ({ location }) => {
    // Someone with a link is here to use it, whoever is signed in.
    if (location.hash === '' && (await isSignedIn())) redirect({ to: '/', throw: true });
  },
  component: SignInPage,
});

function SignInPage() {
  const token = useLocation({ select: (location) => location.hash });
  // Another link is another page, with nothing left of the one before.
  return <SignIn key={token} token={token} />;
}

/** Everything that is only for the owner hangs under this, so no page can forget to ask. */
const owner = createRoute({
  getParentRoute: () => root,
  id: 'owner',
  beforeLoad: async () => {
    if (!(await isSignedIn())) redirect({ to: '/sign-in', throw: true });
  },
});

const home = createRoute({ getParentRoute: () => owner, path: '/', component: App });

export function makeRouter(history?: RouterHistory) {
  return createRouter({
    routeTree: root.addChildren([signIn, owner.addChildren([home])]),
    ...(history && { history }),
  });
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof makeRouter>;
  }
}
