import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';

import {
  type Access as All,
  accessQuery,
  type AiSpent,
  type CanConnect,
  type ModelProvider,
} from '../../api/access';
import type { Spent } from '../../api/models';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import {
  goOnAt,
  oldNews,
  type OldNews,
  useFocusAfterFailure,
  useNow,
  useToast,
} from '../../shell/page-parts';
import { dayName, timeOf } from '../../shell/when';
import {
  Banner,
  Button,
  EmptyState,
  FigureStrip,
  Icon,
  Meter,
  RankList,
  Section,
  Skeleton,
  Toast,
} from '../../ui';
import '../inbox/inbox.css';
import { amountOf, amountsOf, CENT, limitOf, WHOLE } from '../models/words';
import './access.css';
import { AtLimit } from './AtLimit';
import { ConnectDialog } from './ConnectDialog';
import { KeyDialog } from './KeyDialog';
import { ProviderDialog } from './ProviderDialog';
import { useLimit } from './limit';

/** Who provides the models, what they may cost, and what the AI costs (R7-Access). Other
 * services come later. */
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
  const { providers, canConnect, spent, perTask, perTaskBefore } = all;
  const navigate = useNavigate();
  const { busy, saved, save } = useLimit();
  const [managed, setManaged] = useState<string | null>(null);
  const list = useRef<HTMLElement>(null);
  const [connecting, setConnecting] = useState<string | null>(null);
  // Until the owner leaves the page.
  const [connected, setConnected] = useState<string | null>(null);
  useEffect(() => {
    // The dialog gives the focus back to the button that opened it, and that one is gone.
    if (connected !== null) goOnAt(list.current);
  }, [connected]);
  const [replacing, setReplacing] = useState<string | null>(null);
  const [replaced, setReplaced] = useToast<string>();
  const openModels = () => {
    void navigate({ to: '/agents/models' });
  };
  const others = canConnect.filter((one) => !providers.some(({ name }) => name === one.name));
  const manage = ({ id }: ModelProvider) => {
    setManaged(id);
  };
  const close = () => {
    setManaged(null);
  };
  const one = providers.find(({ id }) => id === managed);
  const other = providers.find(({ id }) => id === replacing);
  const endReplacing = () => {
    setReplacing(null);
    // The button that led here is gone with its dialog.
    setTimeout(() => {
      goOnAt(list.current);
    });
  };
  return (
    <Page title={en.pages.access} note={en.access.note} back={useBack()} old={old}>
      <div className="go-withside">
        <div>
          {connected !== null && (
            <Section>
              <Banner
                title={en.access.isConnected(connected)}
                tone="info"
                icon="check"
                action={en.access.openModels}
                onAction={openModels}
              >
                {providers.some(({ name, inUse }) => name === connected && inUse > 0)
                  ? en.access.alreadyUsed
                  : en.access.nobodyUsesIt}
              </Banner>
            </Section>
          )}
          <AtLimit providers={providers} onManage={manage} />
          <section ref={list} tabIndex={-1} className="go-section" aria-label={en.access.providers}>
            <div className="access-head">
              <div>
                <h2>{en.access.providers}</h2>
                <p className="ty-small inbox-soft">{en.access.providersText}</p>
              </div>
              <Button variant="plain" size="sm" onClick={openModels}>
                {en.access.openModels}
              </Button>
            </div>
            {providers.length === 0 && others.length === 0 ? (
              <EmptyState title={en.models.empty} icon="plug">
                {en.access.emptyText}
              </EmptyState>
            ) : (
              <>
                {providers.map((one) => (
                  <Provider
                    key={one.id}
                    one={one}
                    onManage={() => {
                      manage(one);
                    }}
                    {...(canConnect.some(({ name }) => name === one.name) && {
                      onConnect: () => {
                        setConnecting(one.name);
                      },
                    })}
                  />
                ))}
                {others.map((one) => (
                  <Unconnected
                    key={one.name}
                    one={one}
                    onConnect={() => {
                      setConnecting(one.name);
                    }}
                  />
                ))}
              </>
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
      {one && (
        <ProviderDialog
          key={one.id}
          provider={one}
          busy={busy}
          onSave={async (cents) => {
            const wrong = await save(one, cents);
            if (wrong === null) close();
            return wrong;
          }}
          onReplaceKey={() => {
            close();
            setReplacing(one.id);
          }}
          onClose={close}
        />
      )}
      {other && (
        <KeyDialog
          key={other.id}
          provider={other}
          onReplaced={() => {
            endReplacing();
            setReplaced(en.access.keyReplaced(other.name));
          }}
          onClose={endReplacing}
        />
      )}
      {connecting !== null && (
        <ConnectDialog
          all={canConnect}
          first={connecting}
          onConnected={(name) => {
            setConnecting(null);
            setConnected(name);
          }}
          onClose={() => {
            setConnecting(null);
          }}
        />
      )}
      {(saved ?? replaced) !== null && (
        <div className="inbox-toast">
          <Toast>{saved ?? replaced}</Toast>
        </div>
      )}
    </Page>
  );
}

/** With cents, because one task costs little. */
const costOf = (cost: Spent[] | null) => (cost === null ? null : amountsOf(cost, 2));

/** Whether it works, as a word with an icon. */
function State({ connected }: { connected: boolean }) {
  return (
    <span className="go-cstate">
      <Icon name={connected ? 'check' : 'plug'} size={18} />
      {connected ? en.access.state.connected : en.access.state.off}
    </span>
  );
}

function ConnectOne({ name, onConnect }: { name: string; onConnect: () => void }) {
  return (
    <Button size="sm" aria-label={en.access.connectOne(name)} onClick={onConnect}>
      {en.access.connect}
    </Button>
  );
}

/** One that Growth OS can connect to and never did. */
function Unconnected({ one, onConnect }: { one: CanConnect; onConnect: () => void }) {
  return (
    <div className="go-conn">
      <div>
        <b>{one.name}</b>
        <span>{en.access.byKey}</span>
      </div>
      <State connected={false} />
      <ConnectOne name={one.name} onConnect={onConnect} />
    </div>
  );
}

function Provider(props: { one: ModelProvider; onManage: () => void; onConnect?: () => void }) {
  const { one, onManage, onConnect } = props;
  const { name, connected, inUse, hosted, limit, lastUsedAt } = one;
  const now = useNow();
  const last = lastUsedAt === null ? en.access.notUsed : en.access.lastUsed(when(lastUsedAt, now));
  // At its limit it matters more where the work goes than where the models run.
  const away = limit?.stands === 'reached' ? limit.withBackup : 0;
  const rest = away > 0 ? [en.access.onBackups(away)] : [last];
  const where = away > 0 ? [] : [en.access.hosted[hosted]];
  return (
    <div className="go-conn">
      <div>
        <b>{name}</b>
        <span>
          {en.access.provider(inUse, ...where, costThisMonth(one), ...rest)}
          {!connected && ` ${en.access.noKey}`}
        </span>
      </div>
      <State connected={connected} />
      {connected || !onConnect ? (
        <Button size="sm" aria-label={en.access.manageOne(name)} onClick={onManage}>
          {en.access.manage}
        </Button>
      ) : (
        <ConnectOne name={name} onConnect={onConnect} />
      )}
    </div>
  );
}

/** Beside the limit when it has one. What another currency cost does not count against it. */
function costThisMonth({ cost, currency, limit }: ModelProvider): string {
  if (!limit) return en.access.cost(amountsOf(cost));
  const others = cost.filter((spent) => spent.currency !== currency);
  return en.access.costOfLimit(
    amountOf({ millionths: limit.millionths, currency }),
    limitOf(limit.cents, currency),
    others.length === 0 ? null : amountsOf(others),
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
  const limitWords = limitOf(limitCents ?? 0, currency);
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
