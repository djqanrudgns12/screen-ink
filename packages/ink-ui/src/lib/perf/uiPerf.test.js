import test from 'node:test';
import assert from 'node:assert/strict';
import { UI_PERF_MARKER, createUiPerfReporter, summarizeSamples } from './uiPerf.js';

test('summarizeSamples_p50_p95_max_계산', () => {
  assert.deepEqual(summarizeSamples([]), { n: 0, p50: 0, p95: 0, max: 0 });
  const arr = Array.from({ length: 20 }, (_, i) => i + 1);
  const s = summarizeSamples(arr);
  assert.equal(s.n, 20);
  assert.equal(s.p50, 10);
  assert.equal(s.p95, 19);
  assert.equal(s.max, 20);
});

test('createUiPerfReporter_요약_및_400자_이하_전송', () => {
  /** @type {Array<{ level: string, message: string }>} */
  const logs = [];
  const rep = createUiPerfReporter({
    scope: 'draw',
    intervalMs: 0,
    log: (level, message) => logs.push({ level, message }),
  });
  assert.equal(rep.marker, UI_PERF_MARKER);

  // 샘플 없으면 전송하지 않음
  rep.flush();
  assert.equal(logs.length, 0);

  rep.recordPaint(1.25);
  rep.recordPaint(3.75);
  rep.markInput(100);
  rep.flushInputOnRaf(108.4);
  rep.recordDragRaf(16.7, 2.3);
  rep.recordDragRaf(400, 1.1); // 250ms 초과는 새 드래그 시작으로 보고 gap 무시
  rep.flush();

  assert.equal(logs.length, 1);
  assert.equal(logs[0].level, 'info');
  assert.ok(logs[0].message.startsWith('[ui-perf:draw] '));
  assert.ok(logs[0].message.includes('paint(n=2'));
  assert.ok(logs[0].message.includes('in2raf(n=1'));
  assert.ok(logs[0].message.includes('dragGap(n=1'));
  assert.ok(logs[0].message.includes('dragWork(n=2'));
  assert.ok(logs[0].message.length <= 400);

  // dispose 후 추가 기록 무시
  rep.dispose();
  rep.recordPaint(9.9);
  rep.flush();
  assert.equal(logs.length, 1);
});
