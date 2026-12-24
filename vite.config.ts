import { resolve } from 'node:path';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import licenses from './scripts/licenses.js';

// Two pages: the main window (React) and the floating capsule, which is plain TypeScript so it
// appears instantly and costs almost nothing while you dictate.
export default defineConfig({
  plugins: [react(), licenses()],
  root: 'ui',
  publicDir: false,
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    target: 'es2022',
    rollupOptions: {
      input: {
        main: resolve(import.meta.dirname, 'ui/index.html'),
        capsule: resolve(import.meta.dirname, 'ui/capsule.html'),
      },
    },
  },
});
