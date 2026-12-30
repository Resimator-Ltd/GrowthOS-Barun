import { useNavigate } from '@tanstack/react-router';

import type { MapBusiness } from '../../api/map';
import { en } from '../../messages/en';
import { Count, Face, Health } from '../../ui';

/** How far a business is or how much of it runs, and who does it. What stands still is not called running. */
export function stateOf(business: MapBusiness): [string, string] {
  const { stage, running, paused, agents, working, teams } = business;
  const still = agents - working;
  if (paused) return [en.map.paused, en.map.teams(teams, 0)];
  if (running === 'none') return [en.map.stage[stage], en.map.agentsHere(agents, still)];
  if (agents > 0 && working === 0) return [en.map.allStill, en.map.teams(teams, 0)];
  return [en.map.running[running], en.map.teams(teams, still)];
}

/** The card of the design system, with its classes. That one calls a business good when nothing is known
 * about its health, and it has a line that would be empty. */
export function BusinessCard(props: {
  business: MapBusiness;
  /** On the page of its industry it also says how far it is, and who began a task last. */
  withWork?: { name: string; title: string } | null;
}) {
  const { business, withWork } = props;
  const { id, name, line, health, stage, running, questions } = business;
  const navigate = useNavigate();
  const [state, rest] = stateOf(business);
  return (
    <button
      type="button"
      className="go-bcard"
      onClick={() => {
        void navigate({ to: '/business/$businessId', params: { businessId: id } });
      }}
    >
      <span className="go-bhead">
        {health && <Health state={health} mark />}
        <b>{name}</b>
        <Count value={questions} />
      </span>
      {line !== null && <span className="go-line">{line}</span>}
      <span className="go-run">
        <b>{state}</b> {rest}
        {withWork !== undefined && running !== 'none' && en.map.alsoStage(stage)}
      </span>
      {withWork && (
        <span className="go-qwho">
          <Face name={withWork.name} size="sm" />
          <span>
            <b>{withWork.name}</b> {withWork.title}
          </span>
        </span>
      )}
    </button>
  );
}
