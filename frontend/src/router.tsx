import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
  createRootRouteWithContext,
  createRoute,
  createRouter,
  Navigate,
  redirect,
  type RouterHistory,
  useLocation,
  useRouter,
} from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';

import { ask } from './api/ask';
import { api } from './api/client';
import type { QuestionFilter } from './api/questions';
import { isSignedOut, settingsQuery } from './api/settings';
import { en } from './messages/en';
import { filters, Inbox } from './routes/inbox/Inbox';
import { Overview } from './routes/overview/Overview';
import { OneQuestion } from './routes/question/OneQuestion';
import { Ask } from './routes/ask/Ask';
import { CompanyChart } from './routes/agents/CompanyChart';
import { Business } from './routes/business/Business';
import { type Tab, tabOf } from './routes/business/tabs';
import { CityMap } from './routes/map/CityMap';
import { Memory } from './routes/memory/Memory';
import { Access } from './routes/access/Access';
import { Models } from './routes/models/Models';
import { NotBuiltIndustry } from './routes/map/NotBuiltIndustry';
import { OneAgent } from './routes/agent/OneAgent';
import { OneTask } from './routes/task/OneTask';
import { Card, City } from './routes/sign-in/Card';
import { Settings } from './routes/settings/Settings';
import { SignIn } from './routes/sign-in/SignIn';
import { forgetLook } from './shell/look';
import { beyondSettings, pages } from './shell/menu';
import { NotBuilt } from './shell/Page';
import { PageLoading, Shell } from './shell/Shell';
import { Button } from './ui';

/** How long a page may be empty before it says that it is loading. */
const PATIENCE = 300;

async function isSignedIn(): Promise<boolean> {
  const answer = await ask(api.GET('/api/v1/settings'));
  if (answer.failure === null) return true;
  if (answer.failure === 'not-signed-in') return false;
  throw new Error(`the server did not say who is here: ${answer.failure}`);
}

const root = createRootRouteWithContext<{ queries: QueryClient }>()({
  errorComponent: ServerAway,
  // An address that leads nowhere opens Overview (F21).
  notFoundComponent: () => <Navigate to="/overview" replace />,
});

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
    if (location.hash === '' && (await isSignedIn())) {
      redirect({ to: '/overview', throw: true });
    }
  },
  // Whoever comes next starts with nothing of the one before.
  onEnter: ({ context }) => {
    context.queries.clear();
    forgetLook();
  },
  pendingComponent: City,
  component: SignInPage,
});

function SignInPage() {
  const token = useLocation({ select: (location) => location.hash });
  // Another link is another page, with nothing left of the one before.
  return <SignIn key={token} token={token} />;
}

/** The menu around every page of the owner. It has nothing in it that a stranger may not see, and
 * stands there while the route under it still asks who is here. */
const shell = createRoute({ getParentRoute: () => root, id: 'shell', component: Shell });

/** Everything that is only for the owner hangs under this, so no page can forget to ask. The answer
 * is kept, and the shell asks again while the page is open. */
const owner = createRoute({
  getParentRoute: () => shell,
  id: 'owner',
  beforeLoad: async ({ context }) => {
    try {
      await context.queries.query({ ...settingsQuery, staleTime: 'static' });
    } catch (error) {
      if (isSignedOut(error)) redirect({ to: '/sign-in', throw: true });
      throw error;
    }
  },
  pendingComponent: PageLoading,
});

const home = createRoute({
  getParentRoute: () => owner,
  path: '/',
  beforeLoad: () => {
    redirect({ to: '/overview', throw: true });
  },
});

const overview = createRoute({
  getParentRoute: () => owner,
  path: '/overview',
  component: Overview,
});

const inbox = createRoute({
  getParentRoute: () => owner,
  path: '/inbox',
  validateSearch: (search: Record<string, unknown>): { filter?: QuestionFilter } => {
    const filter = filters.find((one) => one === search.filter);
    return filter && filter !== 'all' ? { filter } : {};
  },
  component: function InboxPage() {
    const search: { filter?: QuestionFilter } = inbox.useSearch();
    return <Inbox filter={search.filter ?? 'all'} />;
  },
});

const question = createRoute({
  getParentRoute: () => owner,
  path: '/inbox/$questionId',
  component: function QuestionPage() {
    const { questionId } = question.useParams();
    // Another question is another page, with nothing left of the one before.
    return <OneQuestion key={questionId} id={questionId} />;
  },
});

const task = createRoute({
  getParentRoute: () => owner,
  path: '/task/$taskId',
  component: function TaskPage() {
    const { taskId } = task.useParams();
    // Another task is another page, with nothing left of the one before.
    return <OneTask key={taskId} id={taskId} />;
  },
});

const agent = createRoute({
  getParentRoute: () => owner,
  path: '/agent/$agentId',
  component: function AgentPage() {
    const { agentId } = agent.useParams();
    // Another agent is another page, with nothing left of the one before.
    return <OneAgent key={agentId} id={agentId} />;
  },
});

const asking = createRoute({
  getParentRoute: () => owner,
  path: '/ask',
  /** `to` is "best" or the id of an agent. `talk` is the last question of a talk. */
  validateSearch: (search: Record<string, unknown>): { to?: string; talk?: string } => ({
    ...(typeof search.to === 'string' && { to: search.to }),
    ...(typeof search.talk === 'string' && { talk: search.talk }),
  }),
  component: function AskPage() {
    const search: { to?: string; talk?: string } = asking.useSearch();
    return <Ask to={search.to ?? null} talk={search.talk ?? null} />;
  },
});

const settings = createRoute({
  getParentRoute: () => owner,
  path: '/settings',
  component: Settings,
});

const chart = createRoute({
  getParentRoute: () => owner,
  path: '/agents',
  component: CompanyChart,
});

const map = createRoute({
  getParentRoute: () => owner,
  path: '/map',
  component: CityMap,
});

const production = createRoute({
  getParentRoute: () => owner,
  path: '/production',
  component: function ProductionPage() {
    const navigate = production.useNavigate();
    const back = {
      label: en.menu.map,
      onBack: () => {
        void navigate({ to: '/map' });
      },
    };
    return <NotBuilt title={en.map.production} icon="production" back={back} />;
  },
});

const industry = createRoute({
  getParentRoute: () => owner,
  path: '/industry/$industryId',
  component: function IndustryPage() {
    const { industryId } = industry.useParams();
    // Another one is another page, so that the keyboard begins there.
    return <NotBuiltIndustry key={industryId} id={industryId} />;
  },
});

const business = createRoute({
  getParentRoute: () => owner,
  path: '/business/$businessId',
  validateSearch: (search: Record<string, unknown>): { tab?: Tab } => {
    const tab = tabOf(search.tab);
    return tab === 'plan' ? {} : { tab };
  },
  component: function BusinessPage() {
    const { businessId } = business.useParams();
    // Another one is another page, so that the keyboard begins there.
    const search: { tab?: Tab } = business.useSearch();
    return <Business key={businessId} id={businessId} tab={tabOf(search.tab)} />;
  },
});

const memory = createRoute({
  getParentRoute: () => owner,
  path: '/memory',
  component: Memory,
});

const models = createRoute({
  getParentRoute: () => owner,
  path: '/agents/models',
  validateSearch: (search: Record<string, unknown>): { business?: string } =>
    typeof search.business === 'string' ? { business: search.business } : {},
  component: function ModelsPage() {
    const search: { business?: string } = models.useSearch();
    return <Models business={search.business} />;
  },
});

const access = createRoute({
  getParentRoute: () => owner,
  path: '/access',
  component: Access,
});

const built: string[] = [
  '/access',
  '/agents/models',
  '/overview',
  '/map',
  '/memory',
  '/inbox',
  '/settings',
  '/agents',
];
const ownerPages = [...pages, ...beyondSettings]
  .filter(({ path }) => !built.includes(path))
  .map(({ path, title, icon }) =>
    createRoute({
      getParentRoute: () => owner,
      path,
      component: () => <NotBuilt title={title} icon={icon} />,
    }),
  );

export function makeRouter(history?: RouterHistory) {
  const queries = new QueryClient();
  return createRouter({
    routeTree: root.addChildren([
      signIn,
      shell.addChildren([
        owner.addChildren([
          home,
          overview,
          inbox,
          question,
          task,
          agent,
          asking,
          chart,
          map,
          memory,
          production,
          industry,
          business,
          models,
          access,
          settings,
          ...ownerPages,
        ]),
      ]),
    ]),
    context: { queries },
    defaultPendingMs: PATIENCE,
    Wrap: ({ children }) => <QueryClientProvider client={queries}>{children}</QueryClientProvider>,
    ...(history && { history }),
  });
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof makeRouter>;
  }
}
