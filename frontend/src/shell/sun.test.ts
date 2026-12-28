import { expect, test } from 'vitest';

import { isDark } from './sun';

// Sunrise and sunset in Helsinki, in the time of the city, as sunrise-sunset.org gives them. Five minutes before and after each, the page must know which one it is.
test.each([
  ['sunset', '2026-12-25T15:15:32+02:00', true],
  ['sunrise', '2026-12-25T09:24:58+02:00', false],
  ['sunset', '2026-06-21T22:50:10+03:00', true],
  ['sunrise', '2026-06-21T03:53:56+03:00', false],
  ['sunset', '2026-03-20T18:34:04+02:00', true],
  ['sunrise', '2026-03-20T06:21:21+02:00', false],
])('%s at %s', (_, time, darkAfter) => {
  const at = (minutes: number) => new Date(new Date(time).getTime() + minutes * 60_000);
  expect(isDark(at(5))).toBe(darkAfter);
  expect(isDark(at(-5))).toBe(!darkAfter);
});
