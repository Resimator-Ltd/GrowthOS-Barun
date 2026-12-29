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
  if (/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(text)) return 'an emoji';
  const banned =
    /\b(realm|planet|galaxy|galaxie|bot|assistant|prompt|insight|workflow|pipeline|node)s?\b/i.exec(
      text,
    );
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
    'Finland 🇫🇮',
    'Two galaxies',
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
  [
    '../**/*.{ts,tsx}',
    '!../**/*.test.{ts,tsx}',
    '!../{messages,testing,design-system,ui}/**',
    '!../api/schema.d.ts',
  ],
  { query: '?raw', import: 'default', eager: true },
);

/** Text with a capital letter or a space in it that no one reads. */
const unseen = new Set([
  'input, label, nav',
  'en-GB',
  'Europe/Helsinki',
  '2-digit',
  '/inbox/$questionId',
  '/task/$taskId',
  '/agent/$agentId',
  '/business/$businessId',
  '/industry/$industryId',
  // Stages of a business, as the server names them.
  'Selling',
  'Growing',
  // The names of keys.
  'ArrowDown',
  'ArrowUp',
  'Escape',
  'Enter',
  'Tab',
  'https:',
  'sentBack',
  'https://',
]);

/** Text that stands in the code itself, where the checks above would miss it. Anything that could be
 * a word on screen counts, so a text for the program alone has to be excused by name. */
function loose(source: string): string[] {
  const found: string[] = [];
  const see = (node: ts.Node) => {
    // What the program tells a developer, the names of styles, and where code comes from.
    if (ts.isNewExpression(node) && node.expression.getText() === 'Error') return;
    if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.SuperKeyword) return;
    if (ts.isJsxAttribute(node) && node.name.getText() === 'className') return;
    if (ts.isImportDeclaration(node) || ts.isTypeNode(node)) return;
    if (ts.isJsxText(node) && /\p{L}/u.test(node.text)) found.push(node.text.trim());
    if (
      ts.isStringLiteralLike(node) ||
      ts.isTemplateHead(node) ||
      ts.isTemplateMiddle(node) ||
      ts.isTemplateTail(node)
    ) {
      // Between tags every letter is seen. Elsewhere a single small word may be a name in the code.
      const between = ts.isJsxExpression(node.parent) && ts.isJsxElement(node.parent.parent);
      const seen = between ? /\p{L}/u : /\p{Lu}|\p{L}\s|\s\p{L}/u;
      if (seen.test(node.text) && !unseen.has(node.text)) found.push(node.text.trim());
    }
    ts.forEachChild(node, see);
  };
  see(ts.createSourceFile('x.tsx', source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX));
  return found;
}

test('D11: no page has words of its own', () => {
  expect(Object.keys(sources).length).toBeGreaterThan(8);
  const found = Object.entries(sources).flatMap(([file, source]) =>
    loose(source).map((text) => `${file}: ${text}`),
  );
  expect(found).toEqual([]);
});

test('D11: the check finds words wherever they stand', () => {
  for (const [code, text] of [
    ['const a = <p>There</p>;', 'There'],
    ["const a = <p>{'submit'}</p>;", 'submit'],
    ['const a = <p title="Hello" />;', 'Hello'],
    ["const a = <p>{b ? 'Yes it is' : c}</p>;", 'Yes it is'],
    ['const a = `Since ${b}`;', 'Since'],
    ['const a = `${b} | Growth OS`;', '| Growth OS'],
    ["const foot = [{ id: 'mode', label: 'Night' }];", 'Night'],
  ] as const) {
    expect(loose(code), code).toEqual([text]);
  }
  expect(loose('throw new Error(\'No page\'); const a = <p className="Go on" />;')).toEqual([]);
});
