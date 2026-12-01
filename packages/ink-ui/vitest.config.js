// @screen-ink/ui 컴포넌트 런타임 시험(L2) Vitest 설정
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';

export default defineConfig({
  plugins: [
    svelte(),
    svelteTesting({ autoCleanup: false }),
  ],
  resolve: {
    conditions: ['browser'],
  },
  server: {
    fs: {
      allow: ['../..'],
    },
  },
  test: {
    environment: 'happy-dom',
    include: ['src/**/*.svelte.test.js', 'src/**/*.ct.test.js'],
    setupFiles: ['./src/test/setup.js'],
    restoreMocks: true,
    clearMocks: true,
  },
});
