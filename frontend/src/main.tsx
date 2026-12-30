import { RouterProvider } from '@tanstack/react-router';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import './page.css';
import { makeRouter } from './router';

const root = document.getElementById('root');
if (!root) throw new Error('index.html has no element with the id "root"');

// public/not-started.js looks for this. At first the program shows nothing, so an empty page is no sign.
root.dataset.started = 'yes';
createRoot(root).render(
  <StrictMode>
    <RouterProvider router={makeRouter()} />
  </StrictMode>,
);
