// 캡처 탭 「이미지 파일 저장 시」: 기본값/직접 설정 전환, 빈 항목은 파일·저장 값 표시, PNG면 화질 잠금
import { fireEvent } from '@testing-library/svelte';
import { expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import CapturePage from '../lib/screens/CapturePage.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

/** @param {Element | null} group */
const checkedLabel = (group) => group?.querySelector('.ink-seg-item[data-state="checked"]')?.textContent?.trim();

test('기본값이면 세부 상자가 없고, 직접 설정을 누르면 해당 묶음 키를 켜고 상자를 연다', async () => {
  const client = createFakeClient();
  const spy = vi.spyOn(client, 'updateSetting');
  const { container } = renderWithClient(CapturePage, { client });
  await flushClientState();

  const row = container.querySelector('[data-setting-id="capture.outputCustom"]');
  expect(row).not.toBeNull();
  expect(container.querySelector('[data-setting-id="capture.quickOutputCustom"]')).not.toBeNull();
  expect(container.querySelector('[data-setting-id="capture.format"]')).toBeNull();
  expect(checkedLabel(row)).toBe('기본값');

  const custom = /** @type {HTMLElement} */ ([...(row?.querySelectorAll('.ink-seg-item') ?? [])].find((b) => b.textContent?.trim() === '직접 설정'));
  await fireEvent.click(custom);
  await flushClientState();
  expect(spy).toHaveBeenCalledWith('capture.outputCustom', true);
  expect(container.querySelector('[data-setting-id="capture.format"]')).not.toBeNull();
  // 빠른 캡처 묶음은 그대로 닫혀 있다
  expect(container.querySelector('[data-setting-id="capture.quickFormat"]')).toBeNull();
});

test('빈 항목은 파일·저장 값을 보여 주고, 형식을 고르면 묶음 키에 저장하며 PNG면 화질을 잠근다', async () => {
  const client = createFakeClient();
  for (const [k, v] of [
    ['output.format', 'jpg'],
    ['output.quality', 'compact'],
    ['output.scaleMode', 'max1920'],
    ['capture.quickOutputCustom', true],
    ['capture.quickScaleMode', 'half'],
  ]) {
    await client.updateSetting(k, v);
  }
  const spy = vi.spyOn(client, 'updateSetting');
  const { container } = renderWithClient(CapturePage, { client });
  await flushClientState();

  const fmt = container.querySelector('[data-setting-id="capture.quickFormat"]');
  const qual = container.querySelector('[data-setting-id="capture.quickQuality"]');
  const scale = container.querySelector('[data-setting-id="capture.quickScaleMode"]');
  expect(checkedLabel(fmt)).toBe('JPG');
  expect(checkedLabel(qual)).toBe('가볍게');
  expect(checkedLabel(scale)).toBe('50%');
  expect(qual?.querySelector('em')).toBeNull();

  const png = /** @type {HTMLElement} */ ([...(fmt?.querySelectorAll('.ink-seg-item') ?? [])].find((b) => b.textContent?.trim() === 'PNG'));
  await fireEvent.click(png);
  await flushClientState();
  expect(spy).toHaveBeenCalledWith('capture.quickFormat', 'png');
  expect(qual?.querySelector('em')?.textContent).toBe('PNG는 무손실');
  const qualItems = /** @type {NodeListOf<HTMLButtonElement>} */ (qual?.querySelectorAll('.ink-seg-item'));
  expect([...qualItems].every((b) => b.disabled || b.getAttribute('aria-disabled') === 'true')).toBe(true);
});
