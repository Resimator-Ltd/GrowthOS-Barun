import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';

import * as ui from '../ui';
import { DesignSystemPage } from './DesignSystemPage';

afterEach(cleanup);

function part(look: string, name: string) {
  return within(within(screen.getByRole('region', { name: look })).getByRole('group', { name }));
}

test('the typed module offers every component of the bundle', () => {
  expect(Object.keys(ui).sort()).toEqual(Object.keys(window.GrowthOS).sort());
});

test('a prop that does not exist is a type error', () => {
  // @ts-expect-error -- `colour` is not a prop of Button
  render(<ui.Button colour="red">Raise it</ui.Button>);
});

test.each(['day', 'night'])('the four components work by %s', (look) => {
  render(<DesignSystemPage />);

  expect(part(look, 'Button').getByRole('button', { name: 'Set the focus' })).toBeTruthy();
  for (const word of [/^Good/, /^Watch/, /^Act/]) {
    expect(part(look, 'Health').getByText(word)).toBeTruthy();
  }

  fireEvent.click(part(look, 'Question').getByRole('button', { name: 'Raise it' }));
  expect(part(look, 'Question').getByText('You raised the ad budget to €600.')).toBeTruthy();
  const [undo] = part(look, 'Question').getAllByRole('button', { name: 'Undo' });
  if (!undo) throw new Error('there is no Undo');
  fireEvent.click(undo);
  expect(part(look, 'Question').getByRole('button', { name: 'Raise it' })).toBeTruthy();

  const inbox = () => part(look, 'Sidebar').getAllByRole('button', { name: /Inbox/ })[0];
  expect(inbox()?.getAttribute('aria-current')).toBeNull();
  fireEvent.click(part(look, 'Sidebar').getAllByRole('button', { name: /Inbox/ })[1] ?? undo);
  expect(inbox()?.getAttribute('aria-current')).toBe('page');
});

// The values are those of `air` in design/design-system/tokens.json.
test.each([
  ['day', '#ceeb9d'],
  ['night', '#09105b'],
])('the styles and the %s colours reach the components', (look, air) => {
  render(<DesignSystemPage />);
  const region = getComputedStyle(screen.getByRole('region', { name: look }));
  expect(region.getPropertyValue('--air')).toBe(air);
  // From the rule for `.go`, which every page must be wrapped in.
  expect(region.fontSize).toBe('15px');
});
