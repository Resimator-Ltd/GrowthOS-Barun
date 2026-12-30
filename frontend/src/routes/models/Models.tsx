import { useQuery } from '@tanstack/react-query';
import { Link, useNavigate } from '@tanstack/react-router';

import { type AgentWork, type AllModels, modelsQuery, type OneModel } from '../../api/models';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, type OldNews, useFocusAfterFailure, useNow } from '../../shell/page-parts';
import { sinceDay, timeOf } from '../../shell/when';
import { Banner, EmptyState, Icon, Section, Select, Skeleton, Tag } from '../../ui';
import '../inbox/inbox.css';
import './models.css';
import { amountsOf, inFront, kindOf, usedFor } from './words';

/** The agents that belong to no single business, in the address. */
const NONE = 'none';

/** Which model does which work, and what it costs (R7-Models). What is suggested, tried on past work or
 * decided by a decision model comes later (F30). */
export function Models({ business }: { business: string | undefined }) {
  const known = useQuery({ ...modelsQuery, refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const back = useBack();
  useFocusAfterFailure(failed);

  if (data) return <Loaded all={data} business={business} old={oldNews(known)} />;
  return (
    <Page title={en.pages.models} note={en.models.note} back={back} busy={!failed} ownProblem>
      {failed ? (
        <Section>
          <Banner
            title={en.models.notLoaded}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void refetch();
            }}
          >
            {en.models.notLoadedText}
          </Banner>
        </Section>
      ) : (
        [en.models.byModel, en.models.byAgent].map((part) => (
          <section key={part} className="go-section" aria-label={part}>
            <h2 className="models-title">{part}</h2>
            <Skeleton rows={4} />
          </section>
        ))
      )}
    </Page>
  );
}

function useBack() {
  const navigate = useNavigate();
  return {
    label: en.pages.chart,
    onBack: () => {
      void navigate({ to: '/agents' });
    },
  };
}

function Loaded(props: { all: AllModels; business: string | undefined; old: OldNews }) {
  const { all, business, old } = props;
  const { models, providers, cost, work } = all;
  const back = useBack();
  const navigate = useNavigate();
  const now = useNow();
  if (providers.length === 0) {
    return (
      <Page title={en.pages.models} note={en.models.note} back={back} old={old}>
        <Section>
          <EmptyState
            title={en.models.empty}
            icon="plug"
            action={en.models.addProvider}
            onAction={() => {
              void navigate({ to: '/access' });
            }}
          >
            {en.models.emptyText}
          </EmptyState>
        </Section>
      </Page>
    );
  }
  const writing = models.filter((one) => one.writes).length;
  const counts = en.models.counts(writing, models.length - writing, providers.length);
  const quiet = providers.filter((one) => one.quietSince !== null);
  return (
    <Page
      title={en.pages.models}
      note={`${en.models.note} ${en.models.total(counts, amountsOf(cost))}`}
      back={back}
      old={old}
    >
      <div className="go-withside">
        <div>
          {quiet.map(({ name, quietSince, onBackup }) => (
            <Section key={name}>
              <Banner title={en.models.quiet(name, moment(quietSince ?? '', now))} tone="watch">
                {en.models.onBackup(onBackup)}
              </Banner>
            </Section>
          ))}
          <section className="go-section" aria-label={en.models.byModel}>
            <h2>{en.models.byModel}</h2>
            <p className="ty-small inbox-soft">{en.models.byModelText}</p>
            <div
              className="models-scroll"
              role="group"
              tabIndex={0}
              aria-label={en.models.scrolls(en.models.byModel)}
            >
              <table className="models-table" aria-label={en.models.byModel}>
                <thead>
                  <tr>
                    {en.models.modelColumns.map((name, place) => (
                      <th key={name} scope="col" className={place > 2 ? 'models-number' : ''}>
                        {name}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {models.map((one) => (
                    <ModelRow key={one.id} one={one} />
                  ))}
                </tbody>
              </table>
            </div>
          </section>
          <ByAgent work={work} business={business} />
        </div>
        <div>
          <section className="go-section" aria-label={en.models.rules}>
            <h2 className="models-title">{en.models.rules}</h2>
            {en.models.ruleTexts.map(({ title, text }) => (
              <div key={title} className="models-rule">
                <Icon name="lock" />
                <div>
                  <p className="ty-ui-strong">{title}</p>
                  <p className="ty-small inbox-soft">{text}</p>
                </div>
              </div>
            ))}
          </section>
          <section className="go-section" aria-label={en.models.providers}>
            <h2 className="models-title">{en.models.providers}</h2>
            {providers.map(({ name, inUse, cost }) => (
              <div key={name} className="models-rule">
                <Icon name="plug" />
                <div>
                  <p className="ty-ui-strong">{en.access.listed(name)}</p>
                  <p className="ty-small inbox-soft">
                    {en.models.provider(inUse, amountsOf(cost))}
                  </p>
                </div>
              </div>
            ))}
          </section>
        </div>
      </div>
    </Page>
  );
}

/** The time of today, and else the day before it. */
function moment(at: string, now: Date): string {
  const day = sinceDay(at, now);
  return day === sinceDay(now.toISOString(), now) ? timeOf(at) : en.models.dayAt(day, timeOf(at));
}

function ModelRow({ one }: { one: OneModel }) {
  const { name, provider, hostedInEu, agents, cost, quietSince } = one;
  return (
    <tr>
      <th scope="row">
        {name}
        {quietSince !== null && (
          <span className="models-quiet">
            <Tag icon="watch">{en.models.doesNotAnswer}</Tag>
          </span>
        )}
      </th>
      <td>{en.models.place(provider, hostedInEu)}</td>
      <td>{usedFor(one)}</td>
      <td className="models-number">{agents}</td>
      <td className="models-number">{amountsOf(cost)}</td>
    </tr>
  );
}

function ByAgent({ work, business }: { work: AgentWork[]; business: string | undefined }) {
  const navigate = useNavigate();
  const places = new Map(
    work.map((one) => [one.business?.id ?? NONE, one.business?.name ?? en.models.noBusiness]),
  );
  // Those of a business come first, by name.
  const options = [...places]
    .map(([value, label]) => ({ value, label }))
    .sort(
      (a, b) =>
        Number(a.value === NONE) - Number(b.value === NONE) || a.label.localeCompare(b.label, 'en'),
    );
  const chosen = options.find(({ value }) => value === business) ?? options[0];
  const shown = work.filter((one) => (one.business?.id ?? NONE) === chosen?.value);
  return (
    <section className="go-section" aria-label={en.models.byAgent}>
      <div className="models-head">
        <div>
          <h2>{en.models.byAgent}</h2>
          <p className="ty-small inbox-soft">
            {chosen ? en.models.byAgentText(chosen.label, shown.length) : en.models.noWork}
          </p>
        </div>
        {chosen && options.length > 1 && (
          <div className="models-business">
            <Select
              label={en.models.business}
              options={options}
              value={chosen.value}
              onChange={(value: string) => {
                void navigate({ to: '/agents/models', search: { business: value } });
              }}
            />
          </div>
        )}
      </div>
      {chosen && (
        <div
          className="models-scroll"
          role="group"
          tabIndex={0}
          aria-label={en.models.scrolls(en.models.byAgent)}
        >
          <table className="models-table" aria-label={en.models.byAgent}>
            <thead>
              <tr>
                {en.models.agentColumns.map((name, place) => (
                  <th key={name} scope="col" className={place > 3 ? 'models-number' : ''}>
                    {name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shown.map(({ agent, name, role, kind, model, backup, cost }) => (
                <tr key={`${agent} ${kind}`}>
                  <th scope="row">
                    <Link className="go-link" to="/agent/$agentId" params={{ agentId: agent }}>
                      {en.agent.name(name, role)}
                    </Link>
                  </th>
                  <td>{inFront(kindOf(kind))}</td>
                  <td>{model}</td>
                  <td>{backup}</td>
                  <td className="models-number">{amountsOf(cost)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
