// TimerPage.svelte 런타임 시험:
// - general.theme === 'system' 상태에서 OS 다크/라이트 전환 시 미리보기 이미지 에셋이 반응함 검증
// - readonly일 때 모든 Segmented 단추가 비활성화되고 updateSetting을 부르지 않음 검증
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import TimerPage from '../lib/screens/TimerPage.svelte';
import { TIMER_FACE_PREVIEWS } from '../lib/models/timerAssets.js';
import { flushClientState, renderWithClient } from './helpers.js';

test('TimerPage는 system 테마에서 OS 다크/라이트 변경 시 미리보기 에셋을 즉시 바꾼다', async () => {
  const origMatchMedia = window.matchMedia;
  let matchesDark = false;
  /** @type {Set<(e: any) => void>} */
  const listeners = new Set();

  window.matchMedia = /** @type {any} */ (
    (query) => ({
      matches: query.includes('dark') ? matchesDark : false,
      media: query,
      addEventListener: (_type, fn) => listeners.add(fn),
      removeEventListener: (_type, fn) => listeners.delete(fn),
    })
  );

  try {
    const client = createFakeClient({
      state: {
        settings: { 'general.theme': 'system', 'timer.defaultFace': 'aperture' },
      },
    });
    const { container } = renderWithClient(TimerPage, { client });
    await flushClientState();

    const aperture = TIMER_FACE_PREVIEWS.find((f) => f.id === 'aperture');
    expect(aperture).toBeTruthy();
    const img = /** @type {HTMLImageElement} */ (container.querySelector('.ink-face-img'));
    expect(img.getAttribute('src')).toBe(aperture?.lightAsset);

    matchesDark = true;
    for (const fn of listeners) fn({ matches: true });
    await flushClientState();

    expect(img.getAttribute('src')).toBe(aperture?.darkAsset);
  } finally {
    window.matchMedia = origMatchMedia;
  }
});

test('TimerPage는 readonly일 때 Segmented 단추들이 비활성화되고 클릭해도 updateSetting을 부르지 않는다', async () => {
  const base = createFakeClient();
  let updateCalls = 0;
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return {
        ...s,
        readonly: true,
        settings: { ...s.settings, 'timer.defaultDurationSec': 300 },
      };
    },
    async updateSetting(path, value) {
      updateCalls += 1;
      return base.updateSetting(path, value);
    },
  };

  const { container } = renderWithClient(TimerPage, { client });
  await flushClientState();

  const segs = container.querySelectorAll('.ink-seg');
  expect(segs.length).toBeGreaterThanOrEqual(4);
  for (const seg of segs) {
    expect(seg.hasAttribute('data-disabled')).toBe(true);
  }
  for (const item of container.querySelectorAll('.ink-seg-item')) {
    /** @type {HTMLButtonElement} */ (item).click();
  }
  await flushClientState();
  expect(updateCalls).toBe(0);
});
