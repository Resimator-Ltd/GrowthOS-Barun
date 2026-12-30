import { expect, test } from 'vitest';

/** Without its ending, as an import names it, and as a Mac or Windows reads it. */
function asRead(path: string): string {
  return path.replace(/\.[^./]+$/, '').toLowerCase();
}

test('no two files have the same name on a Mac', () => {
  // A Mac does not tell Commands.tsx from commands.ts. An import of the one loads the other there, and nothing starts.
  const files = Object.keys(import.meta.glob('/src/**/*.{ts,tsx,mts,js,jsx,mjs,json}'));
  expect(files.length).toBeGreaterThan(100);
  const twice = files.filter((one) =>
    files.some((other) => other !== one && asRead(other) === asRead(one)),
  );
  expect(twice).toEqual([]);
});
