import {
  createRootRoute,
  createRoute,
  createRouter,
  redirect,
  type RouterHistory,
  useLocation,
  useRouter,
} from '@tanstack/react-router';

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
  return (
    <Card title={en.errors.connectionLost}>
      <div className="sign-in-button">
        <Button
          variant="brand"
          block
          onClick={() => {
            void router.invalidate();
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
