import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { type ReactNode, useId, useState } from 'react';

import { type Chart, type ChartAgent, chartQuery } from '../../api/agents';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, type OldNews, useFocusAfterFailure } from '../../shell/page-parts';
import { AgentRow, Banner, Button, EmptyState, Face, Section, Skeleton } from '../../ui';
import './chart.css';

/** How many businesses stand there before all are asked for, as in R7-Chart. */
const FEW = 4;

/** Who reports to whom (R7-Chart). Hiring and copying wait for their form (F25). */
export function CompanyChart() {
  const known = useQuery({ ...chartQuery, refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const back = useBack();
  useFocusAfterFailure(failed);

  if (data) return <Loaded chart={data} old={oldNews(known)} />;
  if (failed) {
    return (
      <Page title={en.pages.chart} back={back} ownProblem>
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
      </Page>
    );
  }
  const four = [1, 2, 3, 4].map((place) => (
    <div key={place} className="chart-card">
      <Skeleton rows={3} faces />
    </div>
  ));
  return (
    <Page title={en.pages.chart} note={en.chart.opening} back={back} busy>
      <Section title={en.chart.you}>
        <Skeleton rows={2} faces />
      </Section>
      <Section title={en.chart.shared}>
        <div className="chart-cards">{four}</div>
      </Section>
      <Section title={en.chart.businesses}>
        <div className="chart-cards">{four}</div>
      </Section>
    </Page>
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

function Loaded({ chart, old }: { chart: Chart; old: OldNews }) {
  const { headquarters, auditors, shared, businesses } = chart;
  const [all, setAll] = useState(false);
  const navigate = useNavigate();
  const shown = all ? businesses : businesses.slice(0, FEW);
  const more = businesses.length > FEW;
  // With one business the frame says of each agent to whom it reports.
  const only = businesses.length === 1;
  const allToOwner = headquarters.every(({ reportsTo }) => reportsTo === null);
  return (
    <Page
      title={en.pages.chart}
      note={en.chart.note(chart.agents)}
      back={useBack()}
      old={old}
      actions={
        <Button
          icon="list"
          onClick={() => {
            void navigate({ to: '/agents/models', search: {} });
          }}
        >
          {en.pages.models}
        </Button>
      }
    >
      <Section title={en.chart.you}>
        <div className="chart-owner">
          <Face name={en.chart.you} size="md" />
          <div>
            <p className="ty-ui-strong">{en.chart.owner}</p>
            <p className="ty-small inbox-soft">{en.chart.ownerDoes}</p>
          </div>
        </div>
        {chart.agents === 0 && (
          <EmptyState title={en.chart.nobody} icon="people">
            {en.chart.nobodyText}
          </EmptyState>
        )}
        {headquarters.length + auditors.length > 0 && (
          <div className="chart-cards chart-two chart-first">
            {headquarters.length > 0 && (
              <Card
                name={en.chart.headquarters}
                note={
                  allToOwner
                    ? en.chart.reports(headquarters.length, null)
                    : en.chart.count(headquarters.length)
                }
                agents={headquarters}
                withBoss={!allToOwner}
              />
            )}
            {auditors.length > 0 && (
              <Card name={en.chart.auditors} note={en.chart.auditorsNote} agents={auditors} />
            )}
          </div>
        )}
      </Section>
      {shared.length > 0 && (
        <Section title={en.chart.shared}>
          <div className="chart-cards">
            {shared.map((unit) => (
              <Card
                key={unit.id}
                name={unit.name}
                note={
                  unit.mixed
                    ? en.chart.count(unit.agents.length)
                    : en.chart.reports(unit.agents.length, unit.reportsTo)
                }
                agents={unit.agents}
                withBoss={unit.mixed}
              />
            ))}
          </div>
        </Section>
      )}
      {businesses.length > 0 && (
        <Section
          title={en.chart.businesses}
          note={noteOf(chart, all)}
          action={
            more && (
              <Button
                variant="plain"
                size="sm"
                onClick={() => {
                  setAll(!all);
                }}
              >
                {all ? en.chart.showFew(FEW) : en.chart.showAll(businesses.length)}
              </Button>
            )
          }
        >
          <div className={only ? 'chart-cards chart-two' : 'chart-cards'}>
            {shown.map((unit) => (
              <Card
                key={unit.id}
                name={unit.name}
                note={
                  unit.mixed || unit.agents.length === 0
                    ? en.chart.count(unit.agents.length)
                    : en.chart.team(unit.agents.length, unit.reportsTo)
                }
                agents={unit.agents}
                withBoss={only || unit.mixed}
              />
            ))}
          </div>
        </Section>
      )}
    </Page>
  );
}

function noteOf({ shared, businesses }: Chart, all: boolean): string {
  if (businesses.length === 1) {
    return shared.length > 0 ? en.chart.oneBusiness : en.chart.oneBusinessAlone;
  }
  const agents = businesses.reduce((sum, { agents: team }) => sum + team.length, 0);
  return all || businesses.length <= FEW
    ? en.chart.allBusinesses(businesses.length, agents)
    : en.chart.someBusinesses(FEW, businesses.length);
}

/** One group of agents: a list with a name, so that the chart reads in order without its lines. */
function Card(props: {
  name: string;
  note: string;
  agents: ChartAgent[];
  withBoss?: boolean;
}): ReactNode {
  const { name, note, agents, withBoss } = props;
  const id = useId();
  const navigate = useNavigate();
  return (
    <div className="chart-card">
      <h3 id={id} className="ty-ui-strong">
        {name}
      </h3>
      <p className="ty-small inbox-soft">{note}</p>
      {agents.length > 0 && (
        <ul aria-labelledby={id} className="chart-agents">
          {agents.map((agent) => (
            <li key={agent.id}>
              <AgentRow
                name={agent.name}
                role={agent.role}
                {...(agent.face && { face: agent.face })}
                {...(withBoss && { task: en.chart.reports(1, agent.reportsTo) })}
                onSelect={() => {
                  void navigate({ to: '/agent/$agentId', params: { agentId: agent.id } });
                }}
              />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
