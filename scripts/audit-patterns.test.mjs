import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { collect, judge, RULES, readBaseline } from './audit-patterns.mjs';

function withRepo(files, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'audit-patterns-test-'));
  try {
    for (const [rel, text] of Object.entries(files)) {
      fs.mkdirSync(path.dirname(path.join(dir, rel)), { recursive: true });
      fs.writeFileSync(path.join(dir, rel), text);
    }
    return fn(dir);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
const count = (files, id) => withRepo(files, (d) => collect(d)[id].length);
const UI = 'packages/ink-ui/src/lib/screens/X.svelte';
const PLUGIN = 'crates/tauri-plugin-screen-ink/src/x.rs';

test('P-04: client 호출 결과를 버리면 위반, await·catch·return이면 통과', () => {
  assert.equal(count({ [UI]: `onclick={() => client.run('a.b')}\nvoid client.updateSetting('x', 1);\nclient.undo();` }, 'P-04'), 3);
  assert.equal(count({ [UI]: `await client.run('a');\nclient.run('a').catch(() => {});\nreturn client.run('a');\nconst s = client.getState();\nconst off = client.subscribe(f);` }, 'P-04'), 0);
});

test('P-04: 오류 처리 래퍼(fireAndLog·safeCall) 안의 호출과 여러 줄 .catch 체인은 통과하고, 미처리 여러 줄 void client.*()는 잡아낸다', () => {
  assert.equal(
    count(
      {
        [UI]: [
          `onClose={() => fireAndLog(client, 'x', () => client.run('a'))}`,
          `safeCall(() => client.updateSetting('k', 1));`,
          `fireAndLog(\n  client,\n  'multi',\n  () =>\n    client.run(\n      'a',\n      { ok: true },\n    ),\n);`,
          `safeCall(() =>\n  client.updateSetting(\n    'k',\n    1,\n  ),\n);`,
          `client\n  .updateSetting(\n    'theme',\n    'dark',\n  )\n  .catch(() => {});`,
          `await client.run(\n  'multi.await',\n);`,
        ].join('\n'),
      },
      'P-04',
    ),
    0,
  );
  assert.equal(
    count(
      {
        [UI]: [
          `onClose={() => client.run('a')}`,
          `void client.updateSetting(\n  'unhandled',\n  1,\n);`,
          `onclick={() =>\n  client.run(\n    'multi.unhandled',\n  )\n}`,
        ].join('\n'),
      },
      'P-04',
    ),
    3,
  );
});

test('P-04: 시험 파일과 미리보기는 대상이 아니다', () => {
  assert.equal(count({ 'packages/ink-ui/src/lib/screens/X.svelte.test.js': `client.run('a');`, 'packages/ink-ui/src/preview/M.js': `client.run('a');` }, 'P-04'), 0);
});

test('P-05: setPointerCapture만 있고 lostpointercapture가 없으면 위반', () => {
  assert.equal(count({ [UI]: `el.setPointerCapture(e.pointerId);` }, 'P-05'), 1);
  assert.equal(count({ [UI]: `el.setPointerCapture(1);\n<div onlostpointercapture={end}>` }, 'P-05'), 0);
});

test('P-06: let _ = unsafe { 는 위반', () => {
  assert.equal(count({ 'crates/a/src/x.rs': `let _ = unsafe { DwmFlush() };` }, 'P-06'), 1);
  assert.equal(count({ 'crates/a/src/x.rs': `let r = unsafe { DwmFlush() };` }, 'P-06'), 0);
});

test('P-07: OnceLock에 Result·bool을 영구 저장하면 위반', () => {
  assert.equal(count({ 'crates/a/src/x.rs': `static A: OnceLock<Result<(), String>> = OnceLock::new();\nstatic B: std::sync::OnceLock<bool> = x;` }, 'P-07'), 2);
  assert.equal(count({ 'crates/a/src/x.rs': `static A: OnceLock<String> = OnceLock::new();` }, 'P-07'), 0);
});

test('P-08: sleep만 하는 스레드는 위반, 일하는 스레드와 #[cfg(test)] 내부는 통과', () => {
  assert.equal(count({ 'crates/a/src/x.rs': `std::thread::spawn(move || {\n    std::thread::sleep(d);\n    go();\n});` }, 'P-08'), 1);
  assert.equal(count({ 'crates/a/src/x.rs': `std::thread::spawn(move || {\n    go();\n    std::thread::sleep(d);\n});` }, 'P-08'), 0);
  assert.equal(
    count(
      {
        'crates/a/src/x.rs': `fn prod() {}\n#[cfg(test)]\nmod tests {\n    fn t() {\n        std::thread::spawn(move || {\n            std::thread::sleep(d);\n        });\n    }\n}`,
      },
      'P-08',
    ),
    0,
  );
});

test('P-09: spawn_blocking 블록 안의 thread::sleep은 위반, #[cfg(test)] 내부는 제외', () => {
  assert.equal(
    count(
      {
        'crates/a/src/x.rs': `tauri::async_runtime::spawn_blocking(move || {\n    do_work();\n    std::thread::sleep(d);\n});`,
      },
      'P-09',
    ),
    1,
  );
  assert.equal(
    count(
      {
        'crates/a/src/x.rs': `tauri::async_runtime::spawn(async move {\n    tokio::time::sleep(d).await;\n});\n#[cfg(test)]\nmod tests {\n    fn t() {\n        spawn_blocking(|| { thread::sleep(d); });\n    }\n}`,
      },
      'P-09',
    ),
    0,
  );
});

test('P-11: 전 창 방송 app.emit과 창 핸들 emit은 위반, emit_to·emit_filter는 통과', () => {
  assert.equal(count({ [PLUGIN]: `let _ = app.emit(EVT, 1);\nself.app.emit(EVT, 2);\nw.emit(EVT, 3);` }, 'P-11'), 3);
  assert.equal(count({ [PLUGIN]: `app.emit_to("main", EVT, 1);\napp.emit_filter(EVT, 1, |_| true);` }, 'P-11'), 0);
});

test('공통 계층 cfg(windows|target_os) 속성과 cfg! 매크로 분기를 모두 센다', () => {
  const f = {
    'crates/ink-app/src/a.rs': `#[cfg(windows)]\nfn a() {}\n#[cfg(not(windows))]\nfn b() {}\n#[cfg(target_os = "macos")]\nfn c() {}\nfn e() -> bool { cfg!(any(windows, target_os = "macos")) }\nfn g() -> bool { cfg!(all(not(unix), target_os = "windows")) }\n#[cfg(test)]\nfn d() {}`,
  };
  assert.equal(count(f, 'LAYER-CFG'), 5);
  assert.equal(count({ 'crates/ink-platform-windows/src/a.rs': `#[cfg(windows)]\nfn x() { let _ = cfg!(windows); }` }, 'LAYER-CFG'), 0);
});

test('계층 의존: ink-domain·ink-app이 tauri·ink-platform-*에 의존하면 위반', () => {
  const bad = `[package]\nname = "ink-app"\n[dependencies]\nink-domain = { path = "../ink-domain" }\ntauri = "2"\nink-platform-windows = { path = "../p" }\n`;
  assert.equal(count({ 'crates/ink-app/Cargo.toml': bad }, 'LAYER-DEP'), 2);
  const dev = `[dev-dependencies]\nink-platform-fake = { path = "../f" }\n`;
  assert.equal(count({ 'crates/ink-app/Cargo.toml': dev }, 'LAYER-DEP'), 0);
});

test('audit-ok(P-XX) 예외 표시는 같은 줄·윗줄에서 위반을 면제하고 다른 규칙 표시는 면제하지 않는다', () => {
  assert.equal(count({ 'crates/a/src/x.rs': `let _ = unsafe { f() }; // audit-ok(P-06): 반환값이 의미 없음` }, 'P-06'), 0);
  assert.equal(count({ 'crates/a/src/x.rs': `// audit-ok(P-06): 이유\nlet _ = unsafe { f() };` }, 'P-06'), 0);
  assert.equal(count({ 'crates/a/src/x.rs': `let _ = unsafe { f() }; // audit-ok(P-07): 다른 규칙` }, 'P-06'), 1);
});

test('judge: ratchet은 늘면 실패, 같거나 줄면 통과, 기준 없으면 실패', () => {
  const base = Object.fromEntries(RULES.map((r) => [r.id, 5]));
  const at = (n) => Object.fromEntries(RULES.map((r) => [r.id, n]));
  assert.equal(judge(at(5), base, 'ratchet').failed, false);
  assert.equal(judge(at(4), base, 'ratchet').failed, false);
  assert.match(judge(at(4), base, 'ratchet').lines[0], /줄었어요/);
  assert.equal(judge(at(6), base, 'ratchet').failed, true);
  assert.equal(judge(at(5), {}, 'ratchet').failed, true);
});

test('judge: strict는 한 건이라도 있으면 실패, warn은 실패하지 않는다', () => {
  const at = (n) => Object.fromEntries(RULES.map((r) => [r.id, n]));
  assert.equal(judge(at(1), {}, 'strict').failed, true);
  assert.equal(judge(at(0), {}, 'strict').failed, false);
  assert.equal(judge(at(99), {}, 'warn').failed, false);
});

test('지금 저장소는 기준 이내다(새 위반 없음)', () => {
  const found = collect();
  const counts = Object.fromEntries(Object.entries(found).map(([k, v]) => [k, v.length]));
  assert.equal(judge(counts, readBaseline(), 'ratchet').failed, false);
});
