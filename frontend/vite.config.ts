import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

declare const process: { env: Record<string, string | undefined> };

// Where scripts/dev.sh starts the api.
const api = process.env.GROWTHOS_ADDRESS ?? '127.0.0.1:24681';

export default defineConfig({
  plugins: [react()],
  server: { port: 24680, strictPort: true, proxy: { '/api': `http://${api}` } },
  // With `css`, tests see the real styles, so a missing stylesheet fails them.
  test: { css: true, environment: 'jsdom', include: ['src/**/*.test.{ts,tsx}'] },
});
