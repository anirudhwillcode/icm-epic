// Vite config per the Tauri 2 docs, plus the Vitest config.
import { defineConfig } from 'vitest/config';

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  // Tauri shows its own errors; keep them on screen.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: { ignored: ['**/src-tauri/**', '**/target/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    // WebKitGTK 2.4x and current Chromium: light-dark() and :has() stay as is.
    target: ['es2022', 'chrome123', 'safari17.5'],
    cssTarget: ['chrome123', 'safari17.5'],
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
  test: {
    environment: 'jsdom',
    include: ['tests/**/*.test.js'],
    restoreMocks: true,
    setupFiles: ['tests/setup.js'],
    coverage: {
      provider: 'v8',
      include: ['src/js/**/*.js'],
      exclude: ['src/js/main.js'],
      reporter: ['text', 'html'],
    },
  },
});
