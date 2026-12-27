import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { DesignSystemPage } from './DesignSystemPage';

const root = document.getElementById('root');
if (!root) throw new Error('design-system.html has no element with the id "root"');

createRoot(root).render(
  <StrictMode>
    <DesignSystemPage />
  </StrictMode>,
);
