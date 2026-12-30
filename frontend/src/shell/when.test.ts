import { expect, test } from 'vitest';

import { dayName, deadline, howLong, nextMonth } from './when';

test.each([
  ['2026-12-31T23:59:00+02:00', '1 January'],
  ['2027-01-01T00:01:00+02:00', '1 February'],
  ['2027-02-01T00:01:00+02:00', '1 March'],
  // October has an hour more than its days, and March one less.
  ['2026-10-01T00:30:00+03:00', '1 November'],
  ['2027-03-01T00:30:00+02:00', '1 April'],
  ['2027-03-31T23:30:00+03:00', '1 April'],
])('after %s the next month begins on %s', (now, first) => {
  expect(nextMonth(new Date(now))).toBe(first);
});

test.each([
  // Five minutes to midnight was yesterday, although it is ten minutes ago.
  ['2026-12-24T23:55:00+02:00', '2026-12-25T00:05:00+02:00', 'yesterday'],
  ['2026-12-24T00:05:00+02:00', '2026-12-25T23:55:00+02:00', 'yesterday'],
  ['2026-12-25T00:05:00+02:00', '2026-12-25T23:55:00+02:00', 'today'],
  ['2026-12-23T23:59:00+02:00', '2026-12-25T00:01:00+02:00', 'Wednesday'],
  // The day in Helsinki, and not the one of the server.
  ['2026-12-24T22:30:00Z', '2026-12-25T10:00:00+02:00', 'today'],
  // The night with 25 hours, and the one with 23.
  ['2026-10-25T00:30:00+03:00', '2026-10-25T23:30:00+02:00', 'today'],
  ['2026-03-28T23:30:00+02:00', '2026-03-29T04:30:00+03:00', 'yesterday'],
  ['2026-12-18T10:00:00+02:00', '2026-12-25T10:00:00+02:00', 'Friday 18 December'],
  ['2027-01-03T10:00:00+02:00', '2026-12-25T10:00:00+02:00', 'Sunday 3 January'],
])('%s, seen at %s, is %s', (time, now, name) => {
  expect(dayName(time, new Date(now))).toBe(name);
});

test('a deadline is a time today and a day after that', () => {
  const now = new Date('2026-12-25T10:00:00+02:00');
  expect(deadline('2026-12-25T12:00:00+02:00', now)).toBe('12:00');
  expect(deadline('2026-12-28T09:00:00+02:00', now)).toBe('Monday');
});

test.each([
  [0, '0 minutes'],
  [1, '1 minute'],
  [60, '1 hour'],
  [105, '1 hour 45 minutes'],
  [18 * 60 + 10, '18 hours'],
  [47 * 60, '47 hours'],
  [48 * 60, '2 days'],
])('%i minutes are %s', (minutes, words) => {
  const from = new Date('2026-12-25T10:00:00+02:00');
  expect(howLong(from, new Date(from.getTime() + minutes * 60_000))).toBe(words);
});
