import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

declare const process: { env: Record<string, string | undefined> };

// The api listens here when nothing else is said, see src/main.rs.
const api = process.env.GROWTHOS_ADDRESS ?? '127.0.0.1:8080';

export default defineConfig({
  plugins: [react()],
  server: { port: 5173, strictPort: true, proxy: { '/api': `http://${api}` } },
  // With `css`, tests see the real styles, so a missing stylesheet fails them.
  test: { css: true, environment: 'jsdom', include: ['src/**/*.test.{ts,tsx}'] },
});
