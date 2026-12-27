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
  fireEvent.click(part(look, 'Question').getByRole('button', { name: 'Undo' }));
  expect(part(look, 'Question').getByRole('button', { name: 'Raise it' })).toBeTruthy();

  const inbox = () => part(look, 'Sidebar').getByRole('button', { name: /Inbox/ });
  expect(inbox().getAttribute('aria-current')).toBeNull();
  fireEvent.click(inbox());
  expect(inbox().getAttribute('aria-current')).toBe('page');
});

test('night is switched on where the tokens look for it', () => {
  render(<DesignSystemPage />);
  expect(screen.getByRole('region', { name: 'day' }).dataset.theme).toBeUndefined();
  expect(screen.getByRole('region', { name: 'night' }).dataset.theme).toBe('dark');
});
