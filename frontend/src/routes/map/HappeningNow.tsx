import type { ReactNode } from 'react';

import type { CityMap } from '../../api/map';
import { en } from '../../messages/en';
import { timeOf } from '../../shell/when';
import { Activity, Section } from '../../ui';

/** Who is at which task at this moment, and how many stand still. The same on the map and on Overview. */
export function HappeningNow({ map, action }: { map: CityMap; action?: ReactNode }) {
  const { agents, working, businesses, now } = map;
  return (
    <Section
      title={en.map.now}
      note={en.map.agents(agents, businesses, agents - working)}
      action={action}
    >
      <AtWork now={now} />
    </Section>
  );
}

export function AtWork({ now }: Pick<CityMap, 'now'>) {
  if (now.length === 0) return <p className="ty-small inbox-soft">{en.map.nobodyNow}</p>;
  return (
    <Activity
      items={now.map(({ name, role, title, business, since }) => ({
        name,
        role,
        doing: business === null ? title : en.map.doing(title, business.name),
        time: timeOf(since),
      }))}
    />
  );
}
