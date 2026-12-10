import { test } from 'node:test';
import assert from 'node:assert/strict';
import { STORE_UNAVAILABLE_OFFER, isStoreInstallBlocked, knownVersion, storeDockView } from './updateStore.js';

const idle = { pins: 0, recording: { active: false }, mode: { mode: 'idle' } };
/** @param {ReturnType<typeof storeDockView>} v */
const summary = (v) => v.actions.map((a) => `${a.id}:${a.tone}${a.disabled ? '(막힘)' : ''}${a.enter ? '⏎' : ''}`).join(' ');

test('판 번호는 숫자가 있을 때만 쓴다(Store는 모르면 —)', () => {
  assert.equal(knownVersion('2.0.6'), '2.0.6');
  assert.equal(knownVersion('v2.0.6 '), '2.0.6');
  assert.equal(knownVersion('—'), '');
  assert.equal(knownVersion(''), '');
  assert.equal(knownVersion(undefined), '');
});

test('핀·녹화·판서 중이면 설치를 막는다', () => {
  assert.equal(isStoreInstallBlocked(null), false);
  assert.equal(isStoreInstallBlocked(idle), false);
  assert.equal(isStoreInstallBlocked({ ...idle, pins: 2 }), true);
  assert.equal(isStoreInstallBlocked({ ...idle, recording: { active: true } }), true);
  assert.equal(isStoreInstallBlocked({ ...idle, recording: { active: false, phase: 'finalizing' } }), true);
  assert.equal(isStoreInstallBlocked({ ...idle, mode: { mode: 'draw' } }), true);
});

test('기본은 [Store 열기] · [지금 업데이트](강조, Enter)', () => {
  const v = storeDockView({ status: 'available', offerId: 'store:2.0.6', appState: idle });
  assert.equal(v.phase, 'available');
  assert.equal(summary(v), 'openStore:ghost install:primary⏎');
});

test('앱 상태를 못 읽었거나 작업 중이면 지금 업데이트를 막는다', () => {
  assert.equal(summary(storeDockView({ status: 'available', appState: null })), 'openStore:ghost install:primary(막힘)⏎');
  const busy = storeDockView({ status: 'available', appState: { ...idle, pins: 1 } });
  assert.equal(busy.busy, true);
  assert.equal(summary(busy), 'openStore:ghost install:primary(막힘)⏎');
});

test('설치 중에는 진행 표시 단추를 막아 두고, 진행률을 모르면 맥박으로 그린다', () => {
  const v = storeDockView({ status: 'applying', percent: 47.4, appState: idle });
  assert.equal(v.phase, 'installing');
  assert.equal(v.percent, 47);
  assert.equal(v.indeterminate, false);
  assert.equal(summary(v), 'openStore:ghost installing:primary(막힘)');
  assert.equal(storeDockView({ status: 'applying', percent: 0, appState: idle }).indeterminate, true);
});

test('설치를 마치면 확인(초록, Enter)으로 닫는다', () => {
  const v = storeDockView({ status: 'ready', percent: 0, appState: idle });
  assert.equal(v.phase, 'done');
  assert.equal(v.percent, 100);
  assert.equal(summary(v), 'openStore:ghost confirm:ok⏎');
});

test('실패하면 Store 열기가 강조되고, 다시 시도는 작업이 없을 때만 된다', () => {
  assert.equal(summary(storeDockView({ status: 'error', appState: idle })), 'retry:ghost openStore:primary⏎');
  assert.equal(summary(storeDockView({ status: 'error', appState: { ...idle, pins: 1 } })), 'retry:ghost(막힘) openStore:primary⏎');
  // 설치 요청 자체가 거절돼도 같은 안내로 바뀐다.
  assert.equal(storeDockView({ status: 'available', appState: idle, rejected: true }).phase, 'failed');
});

test('Store API를 쓸 수 없으면 다시 시도 대신 닫기를 둔다', () => {
  const v = storeDockView({ status: 'error', offerId: STORE_UNAVAILABLE_OFFER, appState: idle });
  assert.equal(v.unavailable, true);
  assert.equal(v.canInstall, false);
  assert.equal(summary(v), 'close:ghost openStore:primary⏎');
});
