import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// Tauri 개발 서버(tauri.conf.json devUrl과 같은 포트). 저장소 루트의 docs/shortcuts JSON을 읽으므로 fs.allow를 넓힌다.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    fs: { allow: ['../..'] },
    watch: { ignored: ['**/src-tauri/**', '**/target/**', '**/dist/**'] },
  },
  build: {
    target: 'es2022',
    outDir: 'dist',
    emptyOutDir: true,
    rollupOptions: {
      output: {
        manualChunks(id) {
          const norm = id.replace(/\\/g, '/');
          if (norm.includes('/node_modules/svelte/')) return 'vendor-svelte';
          if (norm.includes('/packages/ink-ui/src/lib/i18n/')) return 'shared-i18n';
          if (norm.endsWith('/packages/ink-client/src/fake.js')) return undefined;
          if (norm.includes('/packages/ink-client/') || norm.includes('/node_modules/@tauri-apps/')) return 'shared-client';
        },
      },
    },
  },
});
