import { render, screen } from '@testing-library/react';
import { expect, test } from 'vitest';

import { App } from './App';

test('shows one page with nothing on it yet', () => {
  render(<App />);
  expect(screen.getByRole('main').textContent).toBe('');
});
