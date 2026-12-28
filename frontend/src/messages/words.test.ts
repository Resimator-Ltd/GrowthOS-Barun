import ts from 'typescript';
import { expect, test } from 'vitest';

import { en } from './en';

/** Every word of the catalogue, with its place in it. */
function words(part: object, place = ''): [string, string][] {
  return Object.entries(part).flatMap(([key, value]: [string, unknown]): [string, string][] => {
    const here = place === '' ? key : `${place}.${key}`;
    if (typeof value === 'function') {
      const made: unknown = (value as (...given: string[]) => unknown)('10:12', '10:12');
      return [[here, String(made)]];
    }
    return typeof value === 'object' && value !== null
      ? words(value, here)
      : [[here, String(value)]];
  });
}

/** What is wrong with a text by R-37 and R-38, or nothing. */
function fault(text: string): string | null {
  if (text.trim() === '') return 'empty';
  if (text.includes('!')) return 'an exclamation mark';
  if (/\p{Extended_Pictographic}/u.test(text)) return 'an emoji';
  const banned =
    /\b(realm|planet|galaxy|bot|assistant|prompt|insight|workflow|pipeline|node)s?\b/i.exec(text);
  if (banned && text !== 'Mail assistant') return `the word "${banned[0]}"`;
  if (/^(cancel|ok|okay|submit|yes)\.?$/i.test(text.trim()))
    return 'a button that names no outcome';
  return null;
}

test('R-37 and R-38: every word of the catalogue is plain', () => {
  const all = words(en);
  expect(all.length).toBeGreaterThan(20);
  expect(all.filter(([, text]) => fault(text) !== null)).toEqual([]);
});

test('R-37 and R-38: the check finds what it looks for', () => {
  const wrong = [
    '',
    'Done!',
    'Sent 🎉',
    'Two workflows',
    'Your Assistant',
    'Cancel',
    'ok',
    'Submit',
  ];
  expect(wrong.map(fault).filter((found) => found === null)).toEqual([]);
  for (const right of ['Keep it', 'Mail assistant', 'Both sides', 'Cancel the call at 14:00']) {
    expect(fault(right)).toBeNull();
  }
});

const sources = import.meta.glob<string>(
  ['../**/*.tsx', '!../**/*.test.tsx', '!../design-system/**'],
  {
    query: '?raw',
    import: 'default',
    eager: true,
  },
);

/** Text that stands in the code of a page itself, where it would be missed by the checks above. */
function loose(source: string): string[] {
  const shown = /^(title|label|note|text|action|alt|placeholder|aria-label|yes|no|hint|error)$/;
  const found: string[] = [];
  const see = (node: ts.Node) => {
    if (ts.isJsxText(node) && /\p{L}/u.test(node.text)) found.push(node.text.trim());
    if (ts.isJsxAttribute(node) && shown.test(node.name.getText()) && node.initializer) {
      const inside = (part: ts.Node) => {
        if (ts.isStringLiteralLike(part) && /\p{L}/u.test(part.text)) found.push(part.text);
        ts.forEachChild(part, inside);
      };
      inside(node.initializer);
    }
    ts.forEachChild(node, see);
  };
  see(ts.createSourceFile('x.tsx', source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX));
  return found;
}

test('D11: no page has words of its own', () => {
  expect(Object.keys(sources).length).toBeGreaterThan(3);
  const found = Object.entries(sources).flatMap(([file, source]) =>
    loose(source).map((text) => `${file}: ${text}`),
  );
  expect(found).toEqual([]);
});

test('D11: the check finds words in a page', () => {
  expect(loose('const a = <p title="Hello">There {b ? "x" : "y"}</p>;')).toEqual([
    'Hello',
    'There',
  ]);
});
