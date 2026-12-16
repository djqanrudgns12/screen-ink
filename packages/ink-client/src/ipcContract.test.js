// 외부 의존 없는 정적 IPC 계약 대조 시험:
// crates/tauri-plugin-screen-ink/src/lib.rs(읽기 전용)의 명령·이벤트 선언과
// tauri.js · fake.js · hub.js 가 어긋나지 않는지 검증한다.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createFakeClient } from './fake.js';
import { EVENT_MAP } from './hub.js';

const SRC_DIR = import.meta.dirname;
const PLUGIN_SRC_DIR = resolve(SRC_DIR, '../../../crates/tauri-plugin-screen-ink/src');
const LIB_RS_PATH = resolve(PLUGIN_SRC_DIR, 'lib.rs');
const TAURI_JS_PATH = resolve(SRC_DIR, 'tauri.js');
const SCREENS_DIR = resolve(SRC_DIR, '../../ink-ui/src/lib/screens');

/** @param {string} rootDir @returns {string[]} */
function collectRustFiles(rootDir) {
  /** @type {string[]} */
  const out = [];
  for (const entry of readdirSync(rootDir, { withFileTypes: true })) {
    const full = resolve(rootDir, entry.name);
    if (entry.isDirectory()) out.push(...collectRustFiles(full));
    else if (entry.isFile() && entry.name.endsWith('.rs')) out.push(full);
  }
  return out;
}

/** @param {string} libRs */
function parseRustInvokeHandlers(libRs) {
  const match = libRs.match(/tauri::generate_handler!\[([\s\S]*?)\]/);
  assert.ok(match, 'lib.rs must contain tauri::generate_handler![...]');
  const body = match[1]
    .replace(/\/\/.*$/gm, '')
    .replace(/#\[[^\]]*\]/g, '');
  /** @type {Set<string>} */
  const cmds = new Set();
  for (const raw of body.split(',')) {
    const trimmed = raw.trim();
    if (!trimmed) continue;
    const seg = trimmed.split('::').pop()?.trim();
    if (seg) cmds.add(seg);
  }
  return cmds;
}

/** @param {string} tauriJs */
function parseTauriClientCommands(tauriJs) {
  /** @type {Set<string>} */
  const cmds = new Set();
  for (const m of tauriJs.matchAll(/callCmd\(\s*['"]([a-z0-9_]+)['"]/g)) {
    cmds.add(m[1]);
  }
  for (const m of tauriJs.matchAll(/plugin:screen-ink\|([a-z0-9_]+)/g)) {
    cmds.add(m[1]);
  }
  return cmds;
}

/** @param {string} tauriJs */
function parseTauriClientMethodNames(tauriJs) {
  const idx = tauriJs.indexOf('  return {\n    getState:');
  assert.ok(idx >= 0, 'tauri.js must contain client return object');
  const body = tauriJs.slice(idx);
  /** @type {Set<string>} */
  const methods = new Set();
  for (const line of body.split('\n')) {
    const propMatch = line.match(/^ {4}(?:async\s+)?([a-zA-Z0-9_]+)\s*(?::|\()/);
    if (propMatch) methods.add(propMatch[1]);
  }
  return methods;
}

/** @param {string} tauriJs */
function parseViewEventsUnion(tauriJs) {
  const match = tauriJs.match(/const VIEW_EVENTS = Object\.freeze\(\{([\s\S]*?)\}\);/);
  assert.ok(match, 'tauri.js must define VIEW_EVENTS');
  /** @type {Set<string>} */
  const events = new Set();
  for (const m of match[1].matchAll(/['"](screen-ink:\/\/[a-z0-9-]+)['"]/g)) {
    events.add(m[1]);
  }
  return events;
}

/** VIEW_EVENTS에서 한 화면(view)이 구독하는 이벤트 목록 @param {string} tauriJs @param {string} view */
function parseViewEvents(tauriJs, view) {
  const match = tauriJs.match(/const VIEW_EVENTS = Object\.freeze\(\{([\s\S]*?)\}\);/);
  assert.ok(match, 'tauri.js must define VIEW_EVENTS');
  const key = /^[a-z]+$/.test(view) ? view : `'${view}'`;
  const entry = match[1].match(new RegExp(`(?:^|\\n)\\s*${key}:\\s*\\[([\\s\\S]*?)\\]`));
  assert.ok(entry, `VIEW_EVENTS.${view} must exist`);
  return new Set([...entry[1].matchAll(/['"](screen-ink:\/\/[a-z0-9-]+)['"]/g)].map((m) => m[1]));
}

test('트레이 팝오버 화면이 처리하는 모든 이벤트 종류가 VIEW_EVENTS.popover 구독 목록에 있다', () => {
  const tauriJs = readFileSync(TAURI_JS_PATH, 'utf8');
  const screen = readFileSync(resolve(SCREENS_DIR, 'TrayPopoverScreen.svelte'), 'utf8');
  /** @type {Map<string, string>} hub 이벤트 종류 → screen-ink:// 이름 */
  const eventByType = new Map(EVENT_MAP.map(([name, to]) => [to({}).type, name]));
  const handledTypes = new Set([...screen.matchAll(/\be\.type\s*===\s*'([A-Za-z]+)'/g)].map((m) => m[1]));
  assert.ok(handledTypes.has('vault'), '팝오버는 보관함 미리보기·잠금 배지를 vault 이벤트로 갱신한다');

  const popover = parseViewEvents(tauriJs, 'popover');
  const missing = [...handledTypes]
    .map((type) => eventByType.get(type))
    .filter((name) => name && !popover.has(name))
    .sort();
  assert.deepEqual(missing, [], `팝오버가 처리하지만 구독하지 않는 이벤트: ${missing.join(', ')}`);
});

test('lib.rs generate_handler 명령 목록과 tauri.js IPC 명령 호출 목록이 1:1로 일치한다', () => {
  const libRs = readFileSync(LIB_RS_PATH, 'utf8');
  const tauriJs = readFileSync(TAURI_JS_PATH, 'utf8');

  const rustCommands = parseRustInvokeHandlers(libRs);
  const clientCommands = parseTauriClientCommands(tauriJs);

  const missingInClient = [...rustCommands].filter((c) => !clientCommands.has(c)).sort();
  const missingInRust = [...clientCommands].filter((c) => !rustCommands.has(c)).sort();

  assert.deepEqual(missingInClient, [], `Rust 명령 중 tauri.js 미연결 항목: ${missingInClient.join(', ')}`);
  assert.deepEqual(missingInRust, [], `tauri.js 명령 중 lib.rs 미등록 항목: ${missingInRust.join(', ')}`);
  assert.ok(rustCommands.size >= 80);
});

test('tauri.js 클라이언트 공개 메서드가 fake.js에도 정합하게 구현되어 있다', () => {
  const tauriJs = readFileSync(TAURI_JS_PATH, 'utf8');
  const tauriMethods = parseTauriClientMethodNames(tauriJs);
  const fake = createFakeClient();

  // savePdf(브라우저 Blob 다운로드 폴백 사용)와 drawFrame(Windows WebView2 공유 버퍼 전용)만 의도적 생략
  const INTENTIONAL_FAKE_OMISSIONS = new Set(['savePdf', 'drawFrame']);

  const missingInFake = [...tauriMethods]
    .filter((name) => !INTENTIONAL_FAKE_OMISSIONS.has(name) && typeof fake[name] !== 'function')
    .sort();

  assert.deepEqual(missingInFake, [], `fake.js 누락 메서드: ${missingInFake.join(', ')}`);
});

test('hub.js EVENT_MAP, tauri.js VIEW_EVENTS, 플러그인 Rust screen-ink:// 이벤트 상수가 어긋나지 않는다', () => {
  const libRs = readFileSync(LIB_RS_PATH, 'utf8');
  const tauriJs = readFileSync(TAURI_JS_PATH, 'utf8');

  const hubEvents = new Set(EVENT_MAP.map(([name]) => name));
  const viewEvents = parseViewEventsUnion(tauriJs);

  const inHubNotView = [...hubEvents].filter((e) => !viewEvents.has(e)).sort();
  const inViewNotHub = [...viewEvents].filter((e) => !hubEvents.has(e)).sort();
  assert.deepEqual(inHubNotView, [], `hub.js에만 있고 VIEW_EVENTS에 없는 이벤트: ${inHubNotView.join(', ')}`);
  assert.deepEqual(inViewNotHub, [], `VIEW_EVENTS에만 있고 hub.js에 없는 이벤트: ${inViewNotHub.join(', ')}`);

  /** @type {Set<string>} */
  const rustEvents = new Set();
  for (const file of collectRustFiles(PLUGIN_SRC_DIR)) {
    const content = readFileSync(file, 'utf8');
    for (const m of content.matchAll(/"(screen-ink:\/\/[a-z0-9-]+)"/g)) {
      rustEvents.add(m[1]);
    }
  }

  // hub.js의 모든 이벤트는 플러그인 Rust 소스에 실제 존재해야 한다
  const unknownHubEvents = [...hubEvents].filter((e) => !rustEvents.has(e)).sort();
  assert.deepEqual(unknownHubEvents, [], `플러그인 Rust 소스에 없는 hub.js 이벤트: ${unknownHubEvents.join(', ')}`);

  // lib.rs의 EVT_* 상수 중 창 직접 수신 전용(셸/섬 도크·세대·마법사 재실행) 외에는 모두 hub.js에 매핑되어야 한다
  const SHELL_DIRECT_EVENTS = new Set([
    'screen-ink://island-dock',
    'screen-ink://island-gen',
    'screen-ink://wizard-replay',
  ]);
  /** @type {string[]} */
  const unmappedLibConsts = [];
  for (const m of libRs.matchAll(/const\s+EVT_[A-Z0-9_]+\s*:\s*&str\s*=\s*"(screen-ink:\/\/[a-z0-9-]+)"/g)) {
    const ev = m[1];
    if (!hubEvents.has(ev) && !SHELL_DIRECT_EVENTS.has(ev)) {
      unmappedLibConsts.push(ev);
    }
  }
  assert.deepEqual(unmappedLibConsts, [], `lib.rs EVT_* 상수 중 hub.js 미매핑 항목: ${unmappedLibConsts.join(', ')}`);
});

test('녹화 테두리와 핀 툴바의 구독 완료 명령은 호출 창 외의 대상 인자를 받지 않는다', async () => {
  const { createTauriClient } = await import('./tauri.js');
  const capabilities = resolve(SRC_DIR, '../../../apps/screen-ink/src-tauri/capabilities');
  const rec = JSON.parse(readFileSync(resolve(capabilities, 'record-frame.json'), 'utf8'));
  assert.ok(rec.permissions.includes('screen-ink:allow-window-content-ready'));
  assert.ok(rec.windows.includes('ink-rec-frame-*'));
  const calls = [];
  for (const view of ['pin-toolbar', 'recframe']) {
    const client = createTauriClient({ view, _invoke: async (cmd, args) => { calls.push([cmd, args]); } });
    await client.windowContentReady();
  }
  assert.deepEqual(calls, [
    ['plugin:screen-ink|window_content_ready', undefined],
    ['plugin:screen-ink|window_content_ready', undefined],
  ]);
});

test('구독 전에 닫힌 핀 툴바는 준비 완료가 늦게 와도 다시 열리지 않는다', async () => {
  const client = createFakeClient();
  await client.pinToolbarOpen(1, { mode: 'card' });
  await client.pinToolbarClose(1);
  const received = [];
  const off = client.subscribe((e) => received.push(e.type));
  await client.windowContentReady();
  off();
  assert.deepEqual(received, []);
});
