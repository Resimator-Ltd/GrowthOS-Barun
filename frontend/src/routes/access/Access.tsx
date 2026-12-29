import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';

import {
  type Access as All,
  accessQuery,
  type AiSpent,
  type ModelProvider,
} from '../../api/access';
import type { Spent } from '../../api/models';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, type OldNews, useFocusAfterFailure, useNow } from '../../shell/page-parts';
import { dayName, timeOf } from '../../shell/when';
import {
  Banner,
  Button,
  EmptyState,
  FigureStrip,
  Meter,
  RankList,
  Section,
  Skeleton,
} from '../../ui';
import '../inbox/inbox.css';
import { amountOf, amountsOf } from '../models/words';
import './access.css';

/** So many millionths of a cent are one cent, and one euro. */
const CENT = 1_000_000;
const WHOLE = 100 * CENT;

/** Who provides the models, and what the AI costs (R7-Access). Keys, limits and services come later. */
export function Access() {
  const known = useQuery({ ...accessQuery, refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const back = useBack();
  useFocusAfterFailure(failed);

  if (data) return <Loaded all={data} old={oldNews(known)} />;
  return (
    <Page title={en.pages.access} note={en.access.note} back={back} busy={!failed} ownProblem>
      {failed ? (
        <Section>
          <Banner
            title={en.access.notLoaded}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void refetch();
            }}
          >
            {en.access.notLoadedText}
          </Banner>
        </Section>
      ) : (
        <div className="go-withside">
          <div>
            <Waiting title={en.access.providers} rows={3} />
            <Waiting title={en.access.spend} rows={3} />
          </div>
          <div>
            <Waiting title={en.access.perTask} rows={1} />
          </div>
        </div>
      )}
    </Page>
  );
}

function Waiting({ title, rows }: { title: string; rows: number }) {
  return (
    <section className="go-section" aria-label={title}>
      <h2 className="access-title">{title}</h2>
      <Skeleton rows={rows} />
    </section>
  );
}

function useBack() {
  const navigate = useNavigate();
  return {
    label: en.menu.settings,
    onBack: () => {
      void navigate({ to: '/settings' });
    },
  };
}

function Loaded({ all, old }: { all: All; old: OldNews }) {
  const { providers, spent, perTask, perTaskBefore } = all;
  const navigate = useNavigate();
  return (
    <Page title={en.pages.access} note={en.access.note} back={useBack()} old={old}>
      <div className="go-withside">
        <div>
          <section className="go-section" aria-label={en.access.providers}>
            <div className="access-head">
              <div>
                <h2>{en.access.providers}</h2>
                <p className="ty-small inbox-soft">{en.access.providersText}</p>
              </div>
              <Button
                variant="plain"
                size="sm"
                onClick={() => {
                  void navigate({ to: '/agents/models' });
                }}
              >
                {en.access.openModels}
              </Button>
            </div>
            {providers.length === 0 ? (
              <EmptyState title={en.models.empty} icon="plug">
                {en.access.emptyText}
              </EmptyState>
            ) : (
              providers.map((one) => <Provider key={one.name} one={one} />)
            )}
          </section>
          <section className="go-section" aria-label={en.access.spend}>
            <h2>{en.access.spend}</h2>
            {spent.some(({ limitCents }) => limitCents !== null) && (
              <p className="ty-small inbox-soft">{en.access.spendText}</p>
            )}
            {spent.length === 0 ? (
              <Total spent={amountsOf([])} />
            ) : (
              spent.map((one) => <Spend key={one.currency} one={one} />)
            )}
          </section>
        </div>
        <div>
          <section className="go-section" aria-label={en.access.who}>
            <h2 className="access-title">{en.access.who}</h2>
            <p className="ty-small inbox-soft">{en.access.whoText}</p>
          </section>
          <section className="go-section" aria-label={en.access.perTask}>
            <h2 className="access-title">{en.access.perTask}</h2>
            <FigureStrip
              columns={2}
              items={[
                { label: en.access.thisMonth, value: costOf(perTask) ?? en.access.noTask },
                {
                  label: en.access.lastMonth,
                  value: costOf(perTaskBefore) ?? en.access.noTaskBefore,
                },
              ]}
            />
          </section>
        </div>
      </div>
    </Page>
  );
}

/** With cents, because one task costs little. */
const costOf = (cost: Spent[] | null) => (cost === null ? null : amountsOf(cost, 2));

function Provider({ one }: { one: ModelProvider }) {
  const { name, inUse, hosted, cost, lastUsedAt } = one;
  const now = useNow();
  const last = lastUsedAt === null ? en.access.notUsed : en.access.lastUsed(when(lastUsedAt, now));
  return (
    <div className="go-conn">
      <div>
        <b>{name}</b>
        <span>{en.access.provider(inUse, en.access.hosted[hosted], amountsOf(cost), last)}</span>
      </div>
    </div>
  );
}

/** The time of today, and else the day before it. */
function when(at: string, now: Date): string {
  const day = dayName(at, now);
  return day === en.time.today ? timeOf(at) : en.access.lastDay(day, timeOf(at));
}

/** What is spent in one currency, beside what the agents may spend together, and by whom. */
function Spend({ one }: { one: AiSpent }) {
  const { currency, millionths, limitCents, groups } = one;
  // One that cost nothing has no bar.
  const paid = groups.filter(({ millionths: amount }) => amount > 0);
  const words = (amount: number, decimals = 0) =>
    amountOf({ millionths: amount, currency }, decimals);
  const limit = limitCents === null ? null : limitCents * CENT;
  const limitWords = words(limit ?? 0, (limitCents ?? 0) % 100 === 0 ? 0 : 2);
  return (
    <div>
      {limit === null ? (
        <Total spent={words(millionths)} />
      ) : (
        <div className="go-budget">
          <div className="go-two">
            <b>{en.access.all}</b>
            <span>{en.access.of(words(millionths), limitWords)}</span>
          </div>
          <Meter
            value={millionths}
            max={limit}
            over={millionths > limit}
            label={en.access.spentOf(words(millionths), limitWords)}
          />
          <div className="go-two">
            <span>
              {millionths < limit
                ? en.access.left(words(neverMore(limit - millionths)))
                : en.access.allUsed}
            </span>
          </div>
        </div>
      )}
      <RankList
        items={paid.map(({ group, agents, millionths: amount }) => ({
          name: en.access.group(en.access.groups[group], agents),
          value: -amount,
          // Money that went out, as everywhere (R-25). "Under €1" and nothing need no sign.
          text: amount < WHOLE ? words(amount) : `−${words(amount)}`,
        }))}
      />
    </div>
  );
}

/** In whole euros, so that no more is left than there is. */
const neverMore = (rest: number) => (rest < WHOLE ? rest : Math.floor(rest / WHOLE) * WHOLE);

function Total({ spent }: { spent: string }) {
  return (
    <div className="go-budget">
      <div className="go-two">
        <b>{en.access.all}</b>
        <span>{spent}</span>
      </div>
    </div>
  );
}
