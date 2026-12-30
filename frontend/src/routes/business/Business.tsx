import { useQuery } from '@tanstack/react-query';
import { Link, Navigate, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';

import {
  type BusinessPlan,
  type PlanGoal,
  type PlannedTask,
  planQuery,
  setGoal,
  type TeamPlan,
} from '../../api/business';
import { inboxQuery } from '../../api/inbox';
import { type CityMap, mapQuery } from '../../api/map';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, useFocusAfterFailure, useNow, useToast } from '../../shell/page-parts';
import { sinceDay, timeOf } from '../../shell/when';
import {
  Banner,
  Button,
  EmptyState,
  FigureStrip,
  GoalBar,
  Health,
  Icon,
  Section,
  Skeleton,
  StageBar,
  Tabs,
  Toast,
} from '../../ui';
import '../inbox/inbox.css';
import './business.css';
import { ChangeGoal, type Wrong } from './ChangeGoal';
import { useFocus } from './Focus';
import { Now, useAskLead } from './Now';
import { type Tab, tabs } from './tabs';

/** In the order in which a business goes through them. */
const stages = Object.keys(en.map.stage);

/** One business. It opens on what happens now. The tabs after the plan come later (F5). */
export function Business({ id, tab }: { id: string; tab: Tab }) {
  const known = useQuery({ ...planQuery(id), refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const onMap = headOf(useQuery({ ...mapQuery, enabled: false }).data, id);
  // The questions stand on "Now", and are as old as they are.
  const inbox = useQuery({ ...inboxQuery, enabled: tab === 'now' });
  const asking = useAskLead();
  const setting = useFocus(id);
  const navigate = useNavigate();
  useFocusAfterFailure(failed);

  // An old link leads where every address without a page leads (F21).
  if (data === null) return <Navigate to="/overview" replace />;
  const head = data ?? onMap;
  // One that is not launched yet hangs under the map, because Production has no page.
  const industry = head?.launched ? head.industry : null;
  const back = {
    label: industry?.name ?? en.menu.map,
    onBack: () => {
      if (industry)
        void navigate({ to: '/industry/$industryId', params: { industryId: industry.id } });
      else void navigate({ to: '/map' });
    },
  };
  return (
    <Page
      title={head?.name ?? en.map.kind.business}
      {...(head && !failed && { note: aboutOf(head) })}
      back={back}
      busy={!data && !failed}
      {...(data
        ? { old: tab === 'now' ? oldNews(known, inbox) : oldNews(known) }
        : { ownProblem: true })}
    >
      {!failed && (
        <TabsBar id={id} tab={tab}>
          {head && (
            <div className="business-stage">
              {head.health && (
                <Health state={head.health}>{en.business.health(en.map.stage[head.stage])}</Health>
              )}
              <StageBar stage={stageOf(head)} />
            </div>
          )}
        </TabsBar>
      )}
      {failed && (
        <Section>
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void refetch();
            }}
          />
        </Section>
      )}
      {!failed && tab !== 'plan' && tab !== 'now' && (
        <Section>
          <EmptyState title={en.pages.notBuiltTitle} icon="city">
            {en.pages.notBuiltText}
          </EmptyState>
        </Section>
      )}
      {tab === 'now' && data && <Now plan={data} asking={asking} setting={setting} />}
      {tab === 'now' && !data && !failed && (
        <Section>
          <Skeleton rows={5} faces />
        </Section>
      )}
      {tab === 'plan' && data && <PlanAndResults plan={data} />}
      {!failed &&
        !data &&
        tab === 'plan' &&
        en.business.loading.map((part) => (
          <section key={part} className="go-section" aria-label={part}>
            <h2 className="business-title">{part}</h2>
            <Skeleton rows={2} />
          </section>
        ))}
    </Page>
  );
}

/** What stands above the tabs. */
type Head = Pick<
  BusinessPlan,
  | 'name'
  | 'industry'
  | 'launched'
  | 'health'
  | 'stage'
  | 'running'
  | 'paused'
  | 'agents'
  | 'working'
>;

/** What the map already knows about a business, for as long as its own page is on the way. */
function headOf(map: CityMap | undefined, id: string): Head | null {
  if (!map) return null;
  const places = [
    { industry: null, launched: false, businesses: map.production },
    { industry: null, launched: true, businesses: map.others },
    ...map.industries.map(({ id, name, businesses }) => ({
      industry: { id, name },
      launched: true,
      businesses,
    })),
  ];
  for (const { industry, launched, businesses } of places) {
    const found = businesses.find((one) => one.id === id);
    if (found) return { ...found, industry, launched };
  }
  return null;
}

function stageOf({ stage }: Head) {
  return (stages.indexOf(stage) + 1) as 1 | 2 | 3 | 4 | 5 | 6 | 7;
}

/** Where it stands and how much of it runs. What stands still is not called running (R-09). */
function aboutOf(head: Head): string {
  const { industry, launched, stage, running, paused, agents, working } = head;
  const still = agents - working;
  const place = launched ? (industry?.name ?? null) : en.business.inProduction;
  if (paused) return en.business.about(place, en.map.paused, 0);
  if (agents > 0 && working === 0) return en.business.about(place, en.map.allStill, 0);
  const does = running === 'none' ? en.map.stage[stage] : en.map.running[running];
  return en.business.about(place, does, still);
}

/** The tabs keep their place on every tab. */
function TabsBar({ id, tab, children }: { id: string; tab: Tab; children?: ReactNode }) {
  const navigate = useNavigate();
  return (
    <div className="go-section business-tabs">
      <Tabs
        label={en.business.parts}
        boxed
        value={tab}
        items={tabs.map((value) => ({ value, label: en.business.tabs[value] }))}
        onChange={(value: string) => {
          const to = tabs.find((one) => one === value) ?? 'now';
          void navigate({
            to: '/business/$businessId',
            params: { businessId: id },
            search: to === 'now' ? {} : { tab: to },
          });
        }}
      />
      {children}
    </div>
  );
}

function PlanAndResults({ plan }: { plan: BusinessPlan }) {
  const { id, goal, teams, week } = plan;
  const { busy, tell } = useTell<BusinessPlan>(planQuery(id).queryKey);
  const [asking, setAsking] = useState(false);
  const [saved, setSaved] = useToast<true>();
  const isEmpty = teams.every(
    ({ goal, plan, wins, misses }) =>
      goal === null && plan.length === 0 && wins.length === 0 && misses.length === 0,
  );

  /** Gives what is wrong, while what was written stays in the dialog. */
  async function onSave(text: string, target: number): Promise<Wrong | null> {
    setSaved(null);
    const why = await tell(
      setGoal(id, text, target),
      ({ goal }) => goal?.text === text && goal.target === target,
    );
    if (why?.failure === 'unreadable-request') return { text: en.business.sayGoal };
    if (why) {
      const { certain, text: what } = why;
      return { target: certain ? en.business.notSaved(what) : en.business.maybeNot(what) };
    }
    setAsking(false);
    setSaved(true);
    return null;
  }

  return (
    <>
      <div className="go-withside">
        <div>
          {isEmpty ? (
            <Section>
              <EmptyState title={en.business.noPlan} icon="note">
                {en.business.noPlanText}
              </EmptyState>
            </Section>
          ) : (
            teams.map((team) => <Team key={team.id} team={team} />)
          )}
        </div>
        <div className="business-side">
          <section className="go-section" aria-label={en.business.teamGoal}>
            <h2 className="business-title">{en.business.teamGoal}</h2>
            {goal ? (
              <Goal goal={goal} />
            ) : (
              <p className="ty-small inbox-soft">{en.business.noGoal}</p>
            )}
            <div className="business-change">
              <Button
                size="sm"
                onClick={() => {
                  setSaved(null);
                  setAsking(true);
                }}
              >
                {goal ? en.business.changeGoal : en.business.setGoal}
              </Button>
            </div>
          </section>
          <section className="go-section" aria-label={en.business.thisWeek}>
            <h2 className="business-title">{en.business.thisWeek}</h2>
            <FigureStrip
              columns={2}
              items={[
                {
                  label: en.business.withProof,
                  value: week.doneWithProof.toLocaleString('en-GB'),
                },
                { label: en.business.sentBack, value: week.sentBack.toLocaleString('en-GB') },
              ]}
            />
          </section>
        </div>
      </div>
      {asking && (
        <ChangeGoal
          goal={goal}
          busy={busy}
          onSave={onSave}
          onClose={() => {
            setAsking(false);
          }}
        />
      )}
      {saved && (
        <div className="inbox-toast">
          <Toast>{en.business.saved}</Toast>
        </div>
      )}
    </>
  );
}

/** How far it is, who says so and when that was (R-17). Without a source there is no figure (F28). */
function Goal({ goal: { text, target, reached } }: { goal: PlanGoal }) {
  const now = useNow();
  if (!reached) {
    return (
      <>
        <p className="ty-ui">{text}</p>
        <p className="ty-small inbox-soft">{en.business.notMeasured(target)}</p>
      </>
    );
  }
  const { amount, source, updatedAt } = reached;
  const day = sinceDay(updatedAt, now);
  return (
    <>
      <GoalBar text={text} now={amount} target={target} />
      <p className="ty-small inbox-soft">
        {en.business.from(
          source,
          sinceDay(now.toISOString(), now) === day ? null : day,
          timeOf(updatedAt),
        )}
      </p>
    </>
  );
}

/** What went wrong has the same room as what went well. */
function Team({ team: { name, goal, plan, wins, misses } }: { team: TeamPlan }) {
  return (
    <section className="go-section" aria-label={name}>
      <h2 className="business-title">{name}</h2>
      <div className="business-team">
        <div>
          {goal && (
            <div className="business-goal">
              <Goal goal={goal} />
            </div>
          )}
          {plan.length === 0 ? (
            <p className="ty-small inbox-soft">{en.business.nothingToday}</p>
          ) : (
            <ul className="go-plan">
              {plan.map((task) => (
                <Work key={task.id} task={task} />
              ))}
            </ul>
          )}
        </div>
        <div className="business-results">
          <h3>{en.business.wentWell}</h3>
          {wins.length === 0 ? (
            <p>{en.business.nothing}</p>
          ) : (
            <ul>
              {wins.map(({ text, task }) => (
                <li key={task + text} className="business-win">
                  <Link className="business-link" to="/task/$taskId" params={{ taskId: task }}>
                    {text}
                  </Link>
                </li>
              ))}
            </ul>
          )}
          <h3>{en.business.wentWrong}</h3>
          {misses.length === 0 ? (
            <p>{en.business.nothing}</p>
          ) : (
            <ul>
              {misses.map(({ text, learned }, place) => (
                <li key={`${String(place)} ${text}`}>
                  {text}
                  {learned !== null && <span>{en.business.learned(learned)}</span>}
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </section>
  );
}

/** The list of the design system knows three states and leads nowhere, so this has its classes. */
function Work({ task: { id, text, who, state } }: { task: PlannedTask }) {
  return (
    <li className="business-work">
      <span className={`go-pmark go-${state}`} aria-hidden="true">
        {state === 'done' && <Icon name="check" size={16} />}
      </span>
      <div>
        <p>
          <Link className="business-link" to="/task/$taskId" params={{ taskId: id }}>
            {text}
          </Link>
        </p>
        <span>{en.business.work(who, state)}</span>
      </div>
    </li>
  );
}
