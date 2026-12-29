import type { Chart, ChartAgent } from '../../api/agents';
import type { CityMap, MapBusiness } from '../../api/map';
import { en } from '../../messages/en';
import { beyondSettings, menu, settings } from '../menu';

/** Something to go to or to do. */
export interface Command {
  key: string;
  label: string;
  note: string;
  icon?: string;
  face?: string | null;
  /** Where it leads. */
  to?: string;
  does?: 'stop' | 'look';
}

const go = (kind: string, to: string, label: string, note: string, icon: string): Command => ({
  key: `${kind} ${to}`,
  label,
  note,
  icon,
  to,
});

/** Everything that can be found, in the order in which it stands before anybody types. */
export function commandsOf(
  waiting: number,
  night: boolean,
  map: CityMap | undefined,
  chart: Chart | undefined,
): Command[] {
  const page = ({ path, label, icon }: { path: string; label: string; icon: string }) =>
    go('page', path, label, en.command.page, icon);
  const inbox = menu.find(({ id }) => id === 'inbox');
  return [
    ...(inbox
      ? [{ ...page(inbox), note: waiting > 0 ? en.command.questions(waiting) : en.command.page }]
      : []),
    {
      key: 'stop',
      label: en.stop.button,
      note: en.stop.title,
      icon: 'close',
      does: 'stop',
    },
    {
      key: 'look',
      label: night ? en.menu.day : en.menu.night,
      note: en.command.look,
      icon: night ? 'day' : 'night',
      does: 'look',
    },
    ...menu.filter(({ id }) => id !== 'inbox').map(page),
    page(settings),
    page({ path: '/ask', label: en.asking.title, icon: 'ask' }),
    page({ path: '/production', label: en.map.production, icon: 'production' }),
    // The private settings have the name of the private side.
    ...beyondSettings
      .filter(({ id }) => id === 'settings')
      .map(({ path, title, icon }) => page({ path, label: title, icon })),
    ...(map ? places(map) : []),
    ...(chart ? people(chart) : []),
  ];
}

function places({ production, industries, others }: CityMap): Command[] {
  const business = ({ id, name }: MapBusiness, note: string) =>
    go('business', `/business/${id}`, name, en.command.business(note), 'city');
  return [
    ...production.map((one) => business(one, en.map.stage[one.stage])),
    ...industries.flatMap(({ name, businesses }) => businesses.map((one) => business(one, name))),
    ...others.map((one) => business(one, en.map.stage[one.stage])),
    ...industries.map(({ id, name }) =>
      go('industry', `/industry/${id}`, name, en.map.kind.industry, 'city'),
    ),
  ];
}

function people({ headquarters, auditors, shared, businesses }: Chart): Command[] {
  const agent = ({ id, name, role, face }: ChartAgent, where: string): Command => ({
    key: `agent:${id}`,
    label: name,
    note: en.command.agent(role, where),
    face,
    to: `/agent/${id}`,
  });
  return [
    ...headquarters.map((one) => agent(one, en.chart.headquarters)),
    ...auditors.map((one) => agent(one, en.chart.auditors)),
    ...[...shared, ...businesses].flatMap(({ name, agents }) =>
      agents.map((one) => agent(one, name)),
    ),
  ];
}

/** What has these letters in its name or its note. A name that begins with them comes first, then one with
 * a word that does, then any other name. */
export function find(commands: Command[], letters: string): Command[] {
  const wanted = letters.trim().toLowerCase();
  if (wanted === '') return commands;
  const rank = ({ label, note }: Command) => {
    const name = label.toLowerCase();
    if (name.startsWith(wanted)) return 0;
    if (name.includes(` ${wanted}`)) return 1;
    if (name.includes(wanted)) return 2;
    return note.toLowerCase().includes(wanted) ? 3 : 4;
  };
  return commands
    .map((command) => ({ command, place: rank(command) }))
    .filter(({ place }) => place < 4)
    .sort((one, other) => one.place - other.place)
    .map(({ command }) => command);
}
