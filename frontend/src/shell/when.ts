import { en } from '../messages/en';

/** The owner's own time, wherever the page is opened (docs/architecture/overview.md). */
const timeZone = 'Europe/Helsinki';

const clock = new Intl.DateTimeFormat('en-GB', { timeZone, hour: '2-digit', minute: '2-digit' });
const weekday = new Intl.DateTimeFormat('en-GB', { timeZone, weekday: 'long' });
const date = new Intl.DateTimeFormat('en-GB', {
  timeZone,
  weekday: 'long',
  day: 'numeric',
  month: 'long',
});
const dayOfMonth = new Intl.DateTimeFormat('en-GB', { timeZone, day: 'numeric', month: 'long' });
const dayOfYear = new Intl.DateTimeFormat('en-GB', {
  timeZone,
  day: 'numeric',
  month: 'long',
  year: 'numeric',
});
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

/** 2 October, with the year when it is another one. */
export function sinceDay(time: string, now: Date): string {
  const year = (of: Date) => parts.formatToParts(of).find(({ type }) => type === 'year')?.value;
  const then = new Date(time);
  const isThisYear = year(then) === year(now);
  return (isThisYear ? dayOfMonth : dayOfYear).format(then);
}

/** The day on which the next month begins, such as 1 January. */
export function nextMonth(now: Date): string {
  const [first = now] = Array.from(
    // One more than the longest month has, because of the night with 25 hours.
    { length: 32 },
    (_, days) => new Date(now.getTime() + (days + 1) * 86_400_000),
  ).filter((day) => dayOfMonth.format(day).startsWith('1 '));
  return dayOfMonth.format(first);
}

/** Friday 25 December. */
export function fullDate(time: Date): string {
  return date.format(time);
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

/** How much time is between two moments, in the two largest parts that are not zero. */
export function howLong(from: Date, to: Date): string {
  const minutes = Math.max(0, Math.floor((to.getTime() - from.getTime()) / 60_000));
  const [days, hours] = [Math.floor(minutes / 1440), Math.floor(minutes / 60)];
  if (days >= 2) return en.time.days(days);
  if (hours >= 6) return en.time.hours(hours);
  if (hours === 0) return en.time.minutes(minutes);
  const rest = minutes % 60;
  return rest === 0 ? en.time.hours(hours) : `${en.time.hours(hours)} ${en.time.minutes(rest)}`;
}

/** Until when an answer counts: the time when it is today, or else the day. */
export function deadline(time: string, now: Date): string {
  const day = dayName(time, now);
  return day === en.time.today ? timeOf(time) : day;
}
