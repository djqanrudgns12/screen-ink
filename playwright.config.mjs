import { defineConfig, devices } from '@playwright/test';

// 시각 골든 기준 PNG는 저장소에 올리지 않는다(무게·플랫폼 차). 기준 커밋에서 한 번
// `npx playwright test e2e/golden --update-snapshots`로 만든 뒤 `.golden/BASE`에 그 커밋을 적어 둔다.
// 다른 폴더를 쓰려면 SCREEN_INK_GOLDEN_DIR로 바꾼다.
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
