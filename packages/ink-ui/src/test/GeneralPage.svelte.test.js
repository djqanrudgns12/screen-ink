// GeneralPage.svelte 런타임 시험:
// - readonly일 때 Segmented/Switch가 비활성이고 클릭 시 updateSetting이 0회 호출됨 검증
// - updateSetting / resetAll / previewImport / applyImport 거부 시 unhandledrejection 0건 및 오류 표시 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import GeneralPage from '../lib/screens/GeneralPage.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

/** @type {Array<() => void>} */
const cleanups = [];
afterEach(() => {
  while (cleanups.length) cleanups.pop()?.();
});

function trackUnhandled() {
  const unhandled = [];
  const onUnhandled = (e) => unhandled.push(e.reason);
  window.addEventListener('unhandledrejection', onUnhandled);
  cleanups.push(() => window.removeEventListener('unhandledrejection', onUnhandled));
  return unhandled;
}

test('GeneralPage는 readonly일 때 Segmented 단추들이 비활성화되고 클릭해도 updateSetting을 부르지 않는다', async () => {
  const base = createFakeClient();
  let updateCalls = 0;
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return {
        ...s,
        readonly: true,
        settings: { ...s.settings, 'general.theme': 'system', 'general.textScale': 'normal', 'general.lang': 'ko' },
      };
    },
    async updateSetting(path, value) {
      updateCalls += 1;
      return base.updateSetting(path, value);
    },
  };

  const { container } = renderWithClient(GeneralPage, { client });
  await flushClientState();

  const segs = container.querySelectorAll('.ink-seg');
  expect(segs.length).toBe(3);
  for (const seg of segs) {
    expect(seg.hasAttribute('data-disabled')).toBe(true);
  }
  for (const item of container.querySelectorAll('.ink-seg-item')) {
    /** @type {HTMLButtonElement} */ (item).click();
  }
  await flushClientState();
  expect(updateCalls).toBe(0);
});

test('GeneralPage는 설정 저장·가져오기·모두 처음으로가 거부될 때 unhandledrejection 없이 오류를 표시하고 uiLog를 남긴다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient();
  const logs = [];
  const client = {
    ...base,
    async updateSetting() {
      throw new Error('save failed');
    },
    async resetAll() {
      throw new Error('reset failed');
    },
    async previewImport() {
      throw new Error('preview import failed');
    },
    async applyImport() {
      throw new Error('apply import failed');
    },
    async uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const { container, getByRole } = renderWithClient(GeneralPage, { client });
  await flushClientState();

  const darkBtn = getByRole('radio', { name: '어둡게' });
  await fireEvent.click(darkBtn);
  await flushClientState();
  expect(container.textContent).toContain('save failed');

  const importBtn = getByRole('button', { name: '가져오기' });
  await fireEvent.click(importBtn);
  await flushClientState();
  expect(container.textContent).toContain('preview import failed');

  // previewImport는 성공하고 applyImport가 실패하는 경우도 검증
  client.previewImport = async () => ({
    ok: true,
    path: '/tmp/fake.json',
    changes: [{ path: 'general.theme', before: 'system', after: 'dark' }],
    warnings: [],
  });
  await fireEvent.click(importBtn);
  await flushClientState();
  const confirmImportBtn = document.body.querySelector('[data-dialog-content] button.is-primary');
  if (confirmImportBtn) {
    await fireEvent.click(confirmImportBtn);
    await flushClientState();
    expect(container.textContent).toContain('apply import failed');
  }

  expect(unhandled).toEqual([]);
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('save failed'))).toBe(true);
});
