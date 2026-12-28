import { en } from '../../messages/en';

/** The owner's own time, wherever the page is opened (docs/architecture/overview.md). */
const timeZone = 'Europe/Helsinki';

const clock = new Intl.DateTimeFormat('en-GB', { timeZone, hour: '2-digit', minute: '2-digit' });
const weekday = new Intl.DateTimeFormat('en-GB', { timeZone, weekday: 'long' });
const date = new Intl.DateTimeFormat('en-GB', { timeZone, day: 'numeric', month: 'long' });
const parts = new Intl.DateTimeFormat('en-GB', {
  timeZone,
  year: 'numeric',
  month: 'numeric',
  day: 'numeric',
});

/** The number of the day in Helsinki, so that two of them can be compared. */
function dayOf(time: Date): number {
  const of = Object.fromEntries(parts.formatToParts(time).map(({ type, value }) => [type, value]));
  return Date.UTC(Number(of.year), Number(of.month) - 1, Number(of.day)) / 86_400_000;
}

export function timeOf(time: string | Date): string {
  return clock.format(new Date(time));
}

/** Today, yesterday, a day of the last or the next week, or a date. */
export function dayName(time: string, now: Date): string {
  const then = new Date(time);
  const away = dayOf(then) - dayOf(now);
  if (away === 0) return en.time.today;
  if (away === -1) return en.time.yesterday;
  return Math.abs(away) < 7 ? weekday.format(then) : date.format(then);
}

/** Until when an answer counts: the time when it is today, or else the day. */
export function deadline(time: string, now: Date): string {
  const day = dayName(time, now);
  return day === en.time.today ? timeOf(time) : day;
}
