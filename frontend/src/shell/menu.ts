import { en } from '../messages/en';

/** The menu, as in the frames. It is fixed: ask the owner before adding an item (R-40). */
export const menu = [
  {
    id: 'overview',
    icon: 'overview',
    label: en.menu.overview,
    path: '/overview',
    title: en.menu.overview,
  },
  { id: 'map', icon: 'map', label: en.menu.map, path: '/map', title: en.menu.map },
  { id: 'inbox', icon: 'inbox', label: en.menu.inbox, path: '/inbox', title: en.menu.inbox },
  {
    id: 'calendar',
    icon: 'calendar',
    label: en.menu.calendar,
    path: '/calendar',
    title: en.menu.calendar,
  },
  {
    id: 'private',
    icon: 'private',
    label: en.menu.private,
    path: '/private',
    title: en.menu.private,
  },
  { id: 'ideas', icon: 'ideas', label: en.menu.ideas, path: '/ideas', title: en.pages.ideas },
  { id: 'lab', icon: 'lab', label: en.menu.lab, path: '/lab', title: en.pages.lab },
  {
    id: 'trading',
    icon: 'trading',
    label: en.menu.trading,
    path: '/trading',
    title: en.menu.trading,
  },
  {
    id: 'money',
    icon: 'money',
    label: en.menu.finances,
    path: '/finances',
    title: en.menu.finances,
  },
  { id: 'memory', icon: 'memory', label: en.menu.memory, path: '/memory', title: en.menu.memory },
  { id: 'world', icon: 'world', label: en.menu.world, path: '/world', title: en.menu.world },
] as const;

/** Stands at the foot of the menu, under the switch between day and night. */
export const settings = {
  id: 'settings',
  icon: 'settings',
  label: en.menu.settings,
  path: '/settings',
  title: en.menu.settings,
} as const;

export const pages = [...menu, settings];

/** Pages that Settings leads to. They are in no menu, so the item they belong to is marked. */
export const beyondSettings = [
  { id: 'settings', icon: 'people', path: '/agents', title: en.pages.chart },
  { id: 'settings', icon: 'watch', path: '/agents/performance', title: en.pages.performance },
  { id: 'settings', icon: 'list', path: '/agents/models', title: en.pages.models },
  { id: 'settings', icon: 'key', path: '/access', title: en.pages.access },
  { id: 'private', icon: 'private', path: '/private/settings', title: en.pages.private },
] as const;

export type Page = (typeof pages)[number] | (typeof beyondSettings)[number];

export function pageAt(path: string): Page {
  // The router opens a page however its address is written, so the menu has to follow.
  const plain = path.toLowerCase().replace(/\/+$/, '');
  // A page inside, such as one question, belongs to the entry that it hangs under.
  // A task and an agent belong to a business, and those are on the map.
  if (/^\/((task|agent|business|industry)\/|production$)/.test(plain))
    return pages.find(({ id }) => id === 'map') ?? menu[0];
  return (
    beyondSettings.find((page) => page.path === plain) ??
    pages.find((page) => plain === page.path || plain.startsWith(`${page.path}/`)) ??
    menu[0]
  );
}
