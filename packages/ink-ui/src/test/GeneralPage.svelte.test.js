// GeneralPage.svelte 런타임 시험:
// - readonly일 때 Segmented/Switch가 비활성이고 클릭 시 updateSetting이 0회 호출됨 검증
// - updateSetting / resetAll / previewImport / applyImport 거부 시 unhandledrejection 0건 및 오류 표시 검증
import { fireEvent } from '@testing-library/svelte';
import { afterEach, expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import GeneralPage from '../lib/screens/GeneralPage.svelte';
import { flushClientState, renderWithClient, setupFakeTimers } from './helpers.js';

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
  let resetCalls = 0;
  const client = {
    ...base,
    async updateSetting() {
      throw new Error('save failed');
    },
    async resetAll() {
      resetCalls += 1;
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
  expect(confirmImportBtn).toBeTruthy();
  await fireEvent.click(/** @type {HTMLElement} */ (confirmImportBtn));
  await flushClientState();
  expect(container.textContent).toContain('apply import failed');
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('apply import failed'))).toBe(true);

  // 모두 처음으로 시트 확인 후 resetAll 거부 검증
  const timers = setupFakeTimers();
  try {
    const resetBtn = getByRole('button', { name: '모두 처음으로' });
    await fireEvent.click(resetBtn);
    await flushClientState();
    await timers.advance(3100);
    const confirmResetBtn = /** @type {HTMLButtonElement | null} */ (
      document.body.querySelector('[data-dialog-content] button.is-danger') ??
        document.body.querySelector('.ink-sheet-content button.is-danger')
    );
    expect(confirmResetBtn).toBeTruthy();
    expect(confirmResetBtn?.disabled).toBe(false);
    await fireEvent.click(/** @type {HTMLElement} */ (confirmResetBtn));
    await flushClientState();
  } finally {
    timers.restore();
  }

  expect(resetCalls).toBe(1);
  expect(container.textContent).toContain('reset failed');
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('reset failed'))).toBe(true);
  expect(unhandled).toEqual([]);
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('save failed'))).toBe(true);
});

test('GeneralPage는 배경 perm.refresh 실패 시 오류 배너를 띄우지 않고 진단 로그만 남기며, 사용자 runAction 재시도 시 이전 오류를 지운다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient();
  const logs = [];
  let exportAttempt = 0;
  const client = {
    ...base,
    async run(action, id, opts) {
      if (action === 'perm.refresh') {
        throw new Error('perm refresh transient');
      }
      if (action === 'settings.export') {
        exportAttempt += 1;
        if (exportAttempt === 1) throw new Error('export boom');
        return undefined;
      }
      return base.run(action, id, opts);
    },
    async uiLog(level, message) {
      logs.push({ level, message });
    },
  };

  const { container, getByRole } = renderWithClient(GeneralPage, { client });
  await flushClientState();

  expect(container.querySelector('.ink-banner[data-kind="problem"]')).toBeNull();
  expect(logs.some((l) => l.level === 'warn' && l.message.includes('perm refresh transient'))).toBe(true);

  window.dispatchEvent(new Event('focus'));
  document.dispatchEvent(new Event('visibilitychange'));
  await flushClientState();
  expect(container.querySelector('.ink-banner[data-kind="problem"]')).toBeNull();

  const exportBtn = getByRole('button', { name: '내보내기' });
  await fireEvent.click(exportBtn);
  await flushClientState();
  const errBanner = container.querySelector('.ink-banner[data-kind="problem"]');
  expect(errBanner).toBeTruthy();
  expect(errBanner?.textContent).toContain('export boom');

  await fireEvent.click(exportBtn);
  await flushClientState();
  expect(container.querySelector('.ink-banner[data-kind="problem"]')).toBeNull();
  expect(unhandled).toEqual([]);
});

test('GeneralPage는 설정 저장이 실패하거나 거부되면 나눔 단추 선택을 실제 설정값으로 되돌린다', async () => {
  const unhandled = trackUnhandled();
  const base = createFakeClient();
  let mode = 'reject';
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return { ...s, settings: { ...s.settings, 'general.theme': 'system' } };
    },
    async updateSetting(path, value) {
      if (mode === 'reject') throw new Error('save failed');
      if (mode === 'refuse') return { ok: false, error: 'refused' };
      return base.updateSetting(path, value);
    },
    async uiLog() {},
  };

  const { getByRole } = renderWithClient(GeneralPage, { client });
  await flushClientState();
  const system = getByRole('radio', { name: '기기 설정' });
  const dark = getByRole('radio', { name: '어둡게' });
  expect(system.getAttribute('aria-checked')).toBe('true');

  await fireEvent.click(dark);
  await flushClientState();
  expect(dark.getAttribute('aria-checked')).toBe('false');
  expect(system.getAttribute('aria-checked')).toBe('true');

  mode = 'refuse';
  await fireEvent.click(dark);
  await flushClientState();
  expect(dark.getAttribute('aria-checked')).toBe('false');
  expect(system.getAttribute('aria-checked')).toBe('true');
  expect(unhandled).toEqual([]);
});

test('GeneralPage는 Windows에서 마이크 권한이 미확인(null)이어도 지원 시 마이크 행과 확인 중 상태를 표시한다', async () => {
  const base = createFakeClient();
  const client = {
    ...base,
    async getState() {
      const s = await base.getState();
      return {
        ...s,
        platform: 'windows',
        microphone: null,
        recording: { ...s.recording, micSupported: true },
        settings: { ...s.settings, 'general.autostart': true, 'record.mic': true },
      };
    },
  };

  const { container } = renderWithClient(GeneralPage, { client });
  await flushClientState();

  const micRow = container.querySelector('[data-setting-id="general.checkup.mic"]');
  expect(micRow).toBeTruthy();
  expect(micRow?.textContent).toContain('확인 중');
  const checkupSection = container.querySelector('[data-setting-id="general.checkup"]');
  expect(checkupSection?.textContent).toContain('확인 중');
  expect(checkupSection?.textContent).not.toContain('모든 항목 정상');
});

test('GeneralPage에는 익명 통계 섹션이 노출되지 않는다', async () => {
  const client = createFakeClient();
  const { container } = renderWithClient(GeneralPage, { client });
  await flushClientState();

  expect(container.querySelector('[data-setting-id="general.telemetry"]')).toBeNull();
  expect(container.querySelector('[data-setting-id="telemetry.enabled"]')).toBeNull();
});
