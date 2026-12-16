// 글자 크기 기억(L2): 도구를 키(T)로 고르든 막대로 고르든 마지막 글자 크기가 되살아나고,
// 판서를 닫았다 다시 열어도(같은 기기의 설정) 이어지는지 본다.
import { cleanup, render } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { tick } from 'svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import DrawOverlay from '../lib/screens/DrawOverlay.svelte';
import { createDefaultAnnotateStyle, parseAnnotateStyle, serializeAnnotateStyle } from '../lib/models/inkSize.js';
import { createPointerEvent, flushClientState } from './helpers.js';

let sessionSeq = 300;

/** @param {ReturnType<typeof createFakeClient>} client @param {{ board?: boolean }} [opts] */
async function openDraw(client, { board = false } = {}) {
  sessionSeq += 1;
  const session = {
    session: sessionSeq,
    board,
    zoomLinked: false,
    monitor: { id: 0, bounds: { x: 0, y: 0, w: 1280, h: 720 }, scale: 1 },
    initialView: { s: 1, tx: 0, ty: 0 },
  };
  const { container } = render(DrawOverlay, { props: { client, session, monitorId: 0 } });
  await flushClientState();
  await nextFrame();
  return /** @type {HTMLElement} */ (container.querySelector('[role="application"]'));
}

/** 그리기 프레임(rAF)까지 흘려 화면 상태 동기화를 끝낸다. */
async function nextFrame() {
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  await tick();
}

/** 닫기(언마운트 = 남은 저장 비우기). */
async function closeDraw() {
  cleanup();
  await flushClientState();
}

/** @param {string} code @param {KeyboardEventInit} [init] */
async function press(code, init = {}) {
  window.dispatchEvent(new KeyboardEvent('keydown', { code, key: code.replace(/^Key/, '').toLowerCase(), bubbles: true, cancelable: true, ...init }));
  await nextFrame();
}

/** 막대의 크기 표시(예: `64pt`)에서 숫자만. @param {HTMLElement} root */
function shownSize(root) {
  const btn = /** @type {HTMLElement} */ (root.querySelector('[data-action="style"]'));
  return Number.parseInt(String(btn.textContent).replace(/[^0-9]/g, ''), 10);
}

/** 화면을 눌러 새 글 상자를 열고 글자 크기(px)를 읽는다. @param {HTMLElement} root */
async function openTextBox(root) {
  root.dispatchEvent(createPointerEvent('pointerdown', { button: 0, buttons: 1, clientX: 300, clientY: 200 }));
  root.dispatchEvent(createPointerEvent('pointerup', { button: 0, buttons: 0, clientX: 300, clientY: 200 }));
  await nextFrame();
  const ta = /** @type {HTMLTextAreaElement} */ (root.querySelector('textarea.ink-text-editor-input'));
  expect(ta).toBeTruthy();
  return Math.round(Number.parseFloat(ta.style.fontSize));
}

/** @param {ReturnType<typeof createFakeClient>} client */
async function savedStyle(client) {
  const s = await client.getState();
  return parseAnnotateStyle(s.settings['annotate.style']);
}

/** 패널이 닫혀 있으면 열고 [굵게]를 누른다(펜 12px · 글자 64pt). @param {HTMLElement} root */
async function setThick(root) {
  if (!root.querySelector('.ink-cw-tick-btn')) {
    /** @type {HTMLButtonElement} */ (root.querySelector('[data-action="style"]')).click();
    await nextFrame();
  }
  /** @type {HTMLButtonElement} */ (root.querySelectorAll('.ink-cw-tick-btn')[2]).click();
  await nextFrame();
}

/** Ctrl+휠 한 칸(위 = 굵게). @param {HTMLElement} root */
async function ctrlWheelUp(root) {
  const wheel = new WheelEvent('wheel', { deltaY: -120, bubbles: true, cancelable: true });
  // happy-dom의 WheelEvent는 수정 키를 채우지 않는다
  Object.defineProperty(wheel, 'ctrlKey', { value: true });
  Object.defineProperty(wheel, 'wheelDeltaY', { value: 120 });
  root.dispatchEvent(wheel);
  await nextFrame();
}

/** 색·굵기 패널의 [굵게](64pt) 누르기. @param {HTMLElement} root */
async function pickThick(root) {
  /** @type {HTMLButtonElement} */ (root.querySelector('[data-action="style"]')).click();
  await nextFrame();
  const ticks = root.querySelectorAll('.ink-cw-tick-btn');
  /** @type {HTMLButtonElement} */ (ticks[2]).click();
  await nextFrame();
}

test('T 키로 고른 글자 크기를 바꾸면 다음에 판서를 열고 T를 눌러도 그 크기로 시작한다', async () => {
  const client = createFakeClient();
  let root = await openDraw(client);
  await press('KeyT');
  expect(shownSize(root)).toBe(24);
  await pickThick(root);
  expect(shownSize(root)).toBe(64);
  await closeDraw();
  expect((await savedStyle(client)).tools.text.size).toBe(64);

  root = await openDraw(client);
  await press('KeyT');
  expect(shownSize(root)).toBe(64);
  expect(await openTextBox(root)).toBe(64);
});

test('펜과 글자를 키로 오가도 서로의 크기를 덮지 않는다', async () => {
  const client = createFakeClient();
  await client.updateSetting('draw.width', 9);
  const root = await openDraw(client);
  expect(shownSize(root)).toBe(9);
  await press('KeyT');
  await pickThick(root);
  await press('KeyP');
  expect(shownSize(root)).toBe(9);
  await press('KeyT');
  expect(shownSize(root)).toBe(64);
});

test('휠(Ctrl+휠)로 바꾼 글자 크기도 저장한다', async () => {
  const client = createFakeClient();
  const root = await openDraw(client);
  await press('KeyT');
  const wheel = new WheelEvent('wheel', { deltaY: -120, bubbles: true, cancelable: true });
  // happy-dom의 WheelEvent는 수정 키를 채우지 않는다
  Object.defineProperty(wheel, 'ctrlKey', { value: true });
  Object.defineProperty(wheel, 'wheelDeltaY', { value: 120 });
  root.dispatchEvent(wheel);
  await nextFrame();
  const size = shownSize(root);
  expect(size).toBeGreaterThan(24);
  await closeDraw();
  expect((await savedStyle(client)).tools.text.size).toBe(size);
});

test('칠판에서 바꾼 글자 크기도 기억하되, 칠판 펜 굵기는 화면 판서 저장값을 덮지 않는다', async () => {
  const client = createFakeClient();
  let root = await openDraw(client, { board: true });
  // 칠판에서 펜 굵게(12px) → 글자 → 다시 펜: 이 칠판 안에서는 이어진다
  await pickThick(root);
  expect(shownSize(root)).toBe(12);
  await press('KeyT');
  /** @type {HTMLButtonElement} */ (root.querySelectorAll('.ink-cw-tick-btn')[2]).click();
  await nextFrame();
  expect(shownSize(root)).toBe(64);
  await press('KeyP');
  expect(shownSize(root)).toBe(12);
  await closeDraw();

  const style = await savedStyle(client);
  expect(style.tools.text.size).toBe(64);
  expect(style.tools.pen.size).toBe(4);
  expect((await client.getState()).settings['draw.width']).toBe(4);

  root = await openDraw(client);
  expect(shownSize(root)).toBe(4);
  await press('KeyT');
  expect(shownSize(root)).toBe(64);
});

test('화면 판서에서 K로 칠판에 갔다 오면 칠판 펜 굵기가 화면 쪽으로 새지 않고, 다시 칠판에 가면 이어진다', async () => {
  const client = createFakeClient();
  const root = await openDraw(client);
  expect(shownSize(root)).toBe(4);
  await press('KeyK');
  expect(root.dataset.board).toBe('true');
  await setThick(root);
  expect(shownSize(root)).toBe(12);

  await press('KeyK');
  expect(root.dataset.board).toBeUndefined();
  expect(shownSize(root)).toBe(4);
  // 화면 판서에서 글자 크기를 저장해도(스타일 전체를 쓴다) 칠판 펜 굵기는 들어가지 않는다
  await press('KeyT');
  await setThick(root);
  expect(shownSize(root)).toBe(64);

  await press('KeyK');
  expect(shownSize(root)).toBe(64);
  await press('KeyP');
  expect(shownSize(root)).toBe(12);
  await closeDraw();

  const style = await savedStyle(client);
  expect(style.tools.pen.size).toBe(4);
  expect(style.tools.text.size).toBe(64);
  expect((await client.getState()).settings['draw.width']).toBe(4);
});

test('저장값이 늦게 와도 그 사이 키로 고른 도구는 저장된 크기를 쓰고, 직접 바꾼 크기만 지킨다', async () => {
  const client = createFakeClient();
  const root = await openDraw(client); // annotate.style이 비어 있어 아직 받은 저장값이 없다
  await press('KeyM');
  expect(shownSize(root)).toBe(16);
  const stored = createDefaultAnnotateStyle();
  stored.tools.marker = { ...stored.tools.marker, size: 30 };
  stored.tools.eraser = { size: 40 };
  await client.updateSetting('annotate.style', serializeAnnotateStyle(stored));
  await flushClientState();
  await nextFrame();
  expect(shownSize(root)).toBe(30);
  await closeDraw();
  expect((await savedStyle(client)).tools.marker.size).toBe(30);

  // 저장값이 오기 전에 휠로 직접 바꾼 크기는 지키고, 다른 도구는 저장값을 쓴다
  const client2 = createFakeClient();
  const root2 = await openDraw(client2);
  await press('KeyM');
  await ctrlWheelUp(root2);
  const wheeled = shownSize(root2);
  expect(wheeled).toBeGreaterThan(16);
  await client2.updateSetting('annotate.style', serializeAnnotateStyle(stored));
  await flushClientState();
  await nextFrame();
  expect(shownSize(root2)).toBe(wheeled);
  await press('KeyD'); // 지우개
  expect(shownSize(root2)).toBe(40);
});
