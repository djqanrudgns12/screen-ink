import { defineConfig, devices } from '@playwright/test';

// 시각 골든 기준 PNG는 고정 Linux 컨테이너 기준으로 `.golden/`에 추적하며 `.golden/BASE`에 기준 커밋을 기록한다.
// 다른 OS나 별도 임시 폴더에서 비교할 때는 `SCREEN_INK_GOLDEN_DIR` 환경변수로 경로를 바꾼다.
const goldenDir = process.env.SCREEN_INK_GOLDEN_DIR || '.golden';

export default defineConfig({
  testDir: 'e2e',
  snapshotPathTemplate: `${goldenDir}/{testFileDir}/{testFileName}-snapshots/{arg}{-projectName}{-platform}{ext}`,
  workers: 1,
  fullyParallel: false,
  retries: 0,
  reporter: [['list']],
  use: {
    baseURL: 'http://localhost:5180',
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
  },
  expect: {
    toHaveScreenshot: {
      maxDiffPixelRatio: 0.0005,
      threshold: 0.1,
      animations: 'disabled',
    },
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
  webServer: {
    command: 'npm run ui:dev',
    port: 5180,
    reuseExistingServer: false,
    timeout: 120000,
  },
});
