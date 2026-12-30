import { RouterProvider } from '@tanstack/react-router';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import './page.css';
import { makeRouter } from './router';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no element with the id "root"');

// What stands there until now is for a program that does not start (index.html).
createRoot(root).render(
  <StrictMode>
    <RouterProvider router={makeRouter()} />
  </StrictMode>,
);
