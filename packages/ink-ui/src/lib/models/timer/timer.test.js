import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

import {
  CLOCK_FACES,
  PRESET_MINUTES,
  TIMER_MODES,
  adjustCountdownSeconds,
  createTimerSnapshot,
  evaluateTimer,
  formatCountdownParts,
  formatDurationLabel,
  formatStopwatchParts,
  pauseTimer,
  recordLap,
  startTimer,
  switchClockFace,
  switchTimerMode,
} from './engine.js';
import {
  computeAlarmPlan,
  nextCountdownBoundaryRemainingMs,
  nextStopwatchBoundaryElapsedMs,
  normalizeWarningDurationSec,
  resolveResumeRecovery,
} from './alarmPlan.js';
import { END_SOUNDS, TICK_SOUNDS, WARNING_SOUNDS, getSoundEntry, recommendedTickForFace } from './soundLibrary.js';
import { computeAudioScheduleTime, createTimerAudioScheduler } from './audioScheduler.js';
import { FLIP_DURATION_MS, createFlipQueue } from './flipQueue.js';
import { TIMER_FONT_CATALOG, computeNumeralMetrics, localizedFontLabel } from './fontMetrics.js';
import { computeApertureArc, computeSwissHandAngles, computeVernierTrack } from './geometry.js';
import {
  classifyTimerForm,
  classifyTimerSurface,
  computeGrowFactor,
  computeSmartTypography,
  isCompactControls,
  isWidgetPopoverFullSheet,
  resolveNoteAlign,
  resolveWidgetHeadline,
  roundDownNoteMaxHeight,
} from './smartLayout.js';
import { createDisplaySyncController, fromRustSettings, toRustSettingValue } from './timerDisplayPreferences.js';
import { DEFAULT_NORMAL_BOUNDS, WIDGET_FORM_PRESETS, createWindowModeTracker, ensureRectOnScreen, snapWindowPosition } from './windowBounds.js';

test('카운트다운·스톱워치 경계 및 정수초 알람 계산이 한 박자도 누락하지 않는다', () => {
  // PRD §8 AC: rem=1000.5ms / elapsed=999.5ms -> 다음 경계 0.5ms
  assert.equal(nextCountdownBoundaryRemainingMs(1000.5), 1000);
  assert.equal(nextCountdownBoundaryRemainingMs(1000.0), 0);
  assert.equal(nextCountdownBoundaryRemainingMs(0), null);

  assert.equal(nextStopwatchBoundaryElapsedMs(999.5), 1000);
  assert.equal(nextStopwatchBoundaryElapsedMs(1000.0), 2000);

  const plan = computeAlarmPlan({
    mode: 'countdown',
    totalMs: 60_000,
    remainingMs: 1000.5,
    elapsedMs: 58_999.5,
    warningEnabled: true,
    warningLeadSec: 10,
    warningDurationSec: 0,
    endEnabled: true,
    warningFired: false,
  });
  assert.equal(plan.nextTickRemainingMs, 1000);
  assert.equal(Math.round(plan.nextTickWaitMs * 10) / 10, 0.5);
  assert.equal(plan.warningDurationSeconds, null); // 0 -> null
  assert.equal(plan.warningWindowActive, true);
  assert.equal(plan.shouldTriggerWarningNow, true);

  assert.equal(formatCountdownParts(1000.5).mainText, '00:02');
  assert.equal(formatCountdownParts(1000.0).mainText, '00:01');
  assert.equal(formatCountdownParts(0).mainText, '00:00');
});

test('절전 복귀 시 30초 이내는 종료음 1회, 30초 초과는 무음 완료하며 지난 틱을 폐기한다', () => {
  const within = resolveResumeRecovery(15_000);
  assert.deepEqual(within, { discardMissedTicks: true, playEndSoundOnce: true, silentComplete: false });

  const exact = resolveResumeRecovery(30_000);
  assert.deepEqual(exact, { discardMissedTicks: true, playEndSoundOnce: true, silentComplete: false });

  const expired = resolveResumeRecovery(30_001);
  assert.deepEqual(expired, { discardMissedTicks: true, playEndSoundOnce: false, silentComplete: true });
});

test('오디오 스케줄러 Lookahead 및 attackOffsetMs 선행 보정 정확도 검증', () => {
  const scheduled = computeAudioScheduleTime({
    targetBoundaryMs: 10_000,
    nowMonoMs: 9920,
    audioCurrentTime: 4.5,
    outputContextTime: 4.49,
    outputPerformanceTime: 9910,
    attackOffsetMs: 22.7,
  });
  // 목표까지의 차(90ms = 0.09s) - attackOffset(0.0227s) = 4.49 + 0.09 - 0.0227 = 4.5573
  assert.ok(Math.abs(scheduled.startAt - 4.5573) < 0.0002, `unexpected startAt: ${scheduled.startAt}`);

  const sched = createTimerAudioScheduler();
  sched.applyMix(65, false);
  assert.equal(sched.generation, 0);
  sched.dispose();
});

test('음원 카탈로그 역할별 19종 존재와 warningDurationSec=0 -> null 변환을 검증한다', () => {
  assert.equal(TICK_SOUNDS.length, 9);
  assert.equal(WARNING_SOUNDS.length, 5);
  assert.equal(END_SOUNDS.length, 5);
  assert.equal(getSoundEntry('tick', 'flip-clack').attackOffsetMs, 1.5);
  assert.equal(recommendedTickForFace('flip'), 'flip-clack');
  assert.equal(normalizeWarningDurationSec(0), null);
  assert.equal(normalizeWarningDurationSec(5), 5);
  assert.equal(toRustSettingValue('warningDurationSeconds', null), 0);

  const prefs = fromRustSettings({
    'timer.warningDurationSec': 0,
    'timer.warningLeadSec': 20,
    'timer.fontId': 'paperlogy',
  });
  assert.equal(prefs.warningDurationSeconds, null);
  assert.equal(prefs.warningLeadSeconds, 20);
  assert.equal(prefs.fontId, 'paperlogy');
});

test('플립 큐 4-슬롯 전환, 59->58->59 역전 코얼레싱, 동값 억제, 일시정지 취소 검증', () => {
  const q = createFlipQueue(['0', '1', '0', '0']);
  // 동일 값 업데이트는 무시
  assert.equal(q.updateDigits(['0', '1', '0', '0'], 1000), false);

  // 01:00 -> 00:59 (분 일의 자리 + 초 두 자리 동시 플립)
  assert.equal(q.updateDigits(['0', '0', '5', '9'], 1000), true);
  let snap = q.snapshot();
  assert.equal(snap[0].flipping, false);
  assert.deepEqual(snap.slice(1).map((s) => [s.prev, s.next, s.flipping]), [
    ['1', '0', true],
    ['0', '5', true],
    ['0', '9', true],
  ]);

  // 180ms 완료 후 정착
  assert.equal(q.tick(1000 + FLIP_DURATION_MS), true);
  snap = q.snapshot();
  assert.equal(snap[3].flipping, false);
  assert.equal(snap[3].curr, '9');

  // 59 -> 58 -> 57 -> 59 빠른 노브 역전: 중간 57 버리고 최종 59만 코얼레싱
  q.updateDigits(['0', '0', '5', '8'], 2000);
  q.updateDigits(['0', '0', '5', '7'], 2040);
  q.updateDigits(['0', '0', '5', '9'], 2080);
  snap = q.snapshot();
  assert.equal(snap[3].flipping, true);
  assert.equal(snap[3].next, '8');
  assert.equal(snap[3].pendingTarget, '9');

  // 1차 플립 종료 -> 대기 중이던 '9' 플립 시작
  q.tick(2000 + FLIP_DURATION_MS);
  snap = q.snapshot();
  assert.equal(snap[3].flipping, true);
  assert.equal(snap[3].prev, '8');
  assert.equal(snap[3].next, '9');
  assert.equal(snap[3].pendingTarget, null);

  // 일시정지/리셋 시 즉시 취소 정착
  assert.equal(q.cancelAll(['0', '0', '5', '9']), true);
  snap = q.snapshot();
  assert.equal(snap[3].flipping, false);
  assert.equal(snap[3].curr, '9');
});

test('다중 창 settingsRevision 동기화가 지연 응답의 역전을 차단한다', async () => {
  /** @type {(res: any) => void} */
  let resolveSlow;
  let calls = 0;
  const states = [];
  const sync = createDisplaySyncController({
    initialState: { settingsRevision: 2, readonly: false, settings: { 'timer.titleScale': 100 } },
    updateSetting: async (path, val) => {
      calls += 1;
      if (calls === 1) {
        return new Promise((r) => {
          resolveSlow = r;
        });
      }
      return { ok: true, state: { settingsRevision: 4, readonly: false, settings: { [path]: val } } };
    },
    onChange: (snap) => states.push(snap),
  });

  // 1) 사용자가 120%로 올렸는데 네트워크/디스크 저장이 지연됨
  const p1 = sync.updatePref('titleScale', 120);
  // 2) 곧바로 140%로 한번 더 변경
  const p2 = sync.updatePref('titleScale', 140);
  assert.equal(sync.snapshot.prefs.titleScale, 140);

  // 오래된 revision=1 이벤트 유입 -> 무시되어야 함
  sync.applyRemoteState({ settingsRevision: 1, settings: { 'timer.titleScale': 80 } });
  assert.equal(sync.snapshot.prefs.titleScale, 140);

  // 뒤늦은 첫 번째 응답(rev 3, 120%) 도착 -> localSeq가 2이므로 140% 유지
  resolveSlow({ ok: true, state: { settingsRevision: 3, readonly: false, settings: { 'timer.titleScale': 120 } } });
  await Promise.all([p1, p2]);
  assert.equal(sync.snapshot.prefs.titleScale, 140);
});

test('타이머 엔진 상태 보존 · 랩 기록 · 시계 탭 전환 검증', () => {
  assert.deepEqual(CLOCK_FACES, ['aperture', 'flip', 'vernier', 'swiss']);
  assert.ok(PRESET_MINUTES.includes(25));

  let s = createTimerSnapshot({ defaultDurationSec: 300, face: 'aperture', title: '모둠 토의', note: '1. 원인 찾기' });
  s = startTimer(s, 10_000);
  let ev = evaluateTimer(s, 15_000);
  assert.equal(ev.remainingMs, 295_000);

  // 탭 전환 시 남은 시간·제목·설명 무손실 보존
  s = switchClockFace(s, 'swiss');
  assert.equal(s.face, 'swiss');
  assert.equal(s.title, '모둠 토의');
  assert.equal(evaluateTimer(s, 15_000).remainingMs, 295_000);

  // 스톱워치 전환·재개·랩·카운트다운 복귀 시 기존 카운트다운 보존
  s = switchTimerMode(s, TIMER_MODES.STOPWATCH, 15_000);
  s = startTimer(s, 20_000);
  s = recordLap(s, 21_250);
  assert.equal(s.laps.length, 1);
  assert.equal(s.laps[0].text, '00:01.25');
  s = pauseTimer(s, 22_000);

  s = switchTimerMode(s, TIMER_MODES.COUNTDOWN, 22_000);
  assert.equal(evaluateTimer(s, 22_000).remainingMs, 295_000);

  // 시간 조정
  s = adjustCountdownSeconds(s, 60, 22_000);
  assert.equal(evaluateTimer(s, 22_000).parts.mainText, '05:55');
});

test('글꼴 실측 · 스마트 타이포 · 한국어 Anti-Orphan · 창 3경로 복원 검증', () => {
  const m1 = computeNumeralMetrics('59:59', '.99', 'mono');
  const m2 = computeNumeralMetrics('1:00:00', '.00', 'mono');
  const m3 = computeNumeralMetrics('10:00:00', '.00', 'mono');
  assert.ok(m2.totalRunUnits > m1.totalRunUnits);
  assert.ok(m3.totalRunUnits > m2.totalRunUnits);
  assert.equal(formatStopwatchParts(3_600_000).fullText, '1:00:00.00');
  assert.equal(formatStopwatchParts(36_000_000).fullText, '10:00:00.00');

  const wide = classifyTimerSurface(1120, 700);
  const snug = classifyTimerSurface(320, 220);
  assert.equal(wide.snugWidget, false);
  assert.equal(snug.snugWidget, true);
  assert.equal(isCompactControls(wide, 660), true);
  assert.equal(isWidgetPopoverFullSheet(310, 260, 310, 260), true);
  assert.equal(isWidgetPopoverFullSheet(340, 290, 340, 290), false);
  assert.equal(resolveWidgetHeadline('', '발표 준비 1분 전'), '발표 준비 1분 전');

  const shortNote = computeSmartTypography({
    mainW: 840,
    mainH: 520,
    title: '수학 모둠 활동',
    note: '짝과 함께 핵심 개념 정리하기',
    titleScale: 100,
    noteScale: 100,
    noteAlign: 'auto',
  });
  assert.equal(shortNote.noteAlign, 'center');
  assert.equal(shortNote.noteLineCount, 1);

  const listNote = computeSmartTypography({
    mainW: 840,
    mainH: 520,
    title: '과학 실험 단계',
    note: '1. 비커에 물 50ml 채우기\n2. 시약 두 방울 떨어뜨리기\n3. 색 변화 기록하기',
    titleScale: 130,
    noteScale: 140,
    noteAlign: 'auto',
  });
  assert.equal(listNote.noteAlign, 'left');
  assert.ok(listNote.noteLineCount >= 3);
  assert.ok(listNote.titlePx > shortNote.titlePx);
  assert.equal(resolveNoteAlign('center', '1. 줄\n2. 줄', 2), 'center');
  assert.equal(roundDownNoteMaxHeight(100, 20, 1.54), 92); // floor(100/30.8)=3 -> 3*30.8=92.4 -> floor 92

  // 기하 · 스위스 1초 스텝 vs 부드러운 스윕
  const smoothSwiss = computeSwissHandAngles({ mode: 'countdown', remainingMs: 12_350, elapsedMs: 0, totalMs: 60_000, stepMode: false });
  const stepSwiss = computeSwissHandAngles({ mode: 'countdown', remainingMs: 12_350, elapsedMs: 0, totalMs: 60_000, stepMode: true });
  assert.notEqual(smoothSwiss.secondDeg, stepSwiss.secondDeg);
  assert.ok(computeApertureArc(100, 0.5).dashOffset > 0);
  assert.ok(Number.isFinite(computeVernierTrack({ mode: 'countdown', remainingMs: 15_000, elapsedMs: 0 }).railShiftPx));

  // 창 복원 3경로 + 스냅
  const tracker = createWindowModeTracker();
  tracker.recordBounds({ x: 100, y: 100, width: 920, height: 620 }, false);
  tracker.enterFullscreen({ settingsOpen: true, isShrunkSnug: true });
  tracker.recordBounds({ x: 50, y: 50, width: 320, height: 220 }, true); // fullscreen 중 무시
  const exit = tracker.exitFullscreen();
  assert.equal(exit.restoreSettings, true);
  assert.equal(exit.target.width, 320); // snug 위젯 기본/현재 크기 복원

  const snapped = snapWindowPosition({ x: 5, y: 6, width: 300, height: 200 }, { x: 0, y: 0, width: 1920, height: 1080 });
  assert.equal(snapped.x, 0);
  assert.equal(snapped.y, 0);

  // LC-29: 멀리 떨어진 창에는 자석 스냅하지 않고, 인접 구간만 스냅한다
  const farOther = [{ x: 400, y: 700, width: 300, height: 200 }];
  const notSnappedX = snapWindowPosition({ x: 705, y: 100, width: 300, height: 200 }, { x: 0, y: 0, width: 1920, height: 1080 }, farOther);
  assert.equal(notSnappedX.x, 705);
  const nearOther = [{ x: 400, y: 120, width: 300, height: 200 }];
  const snappedX = snapWindowPosition({ x: 706, y: 100, width: 300, height: 200 }, { x: 0, y: 0, width: 1920, height: 1080 }, nearOther);
  assert.equal(snappedX.x, 700);

  // LC-17: 실행 중 + 시간 조절 시 warningFired가 재무장된다
  const baseRun = startTimer(createTimerSnapshot({ defaultDurationSec: 30 }), 1000);
  const fired = { ...baseRun, warningFired: true };
  const adjustedUp = adjustCountdownSeconds(fired, 15, 2000);
  assert.equal(adjustedUp.running, true);
  assert.equal(adjustedUp.warningFired, false);
});

test('C2-19: audioScheduler가 playPreview 경합(취소·음소거), start 예외 노드 누수, offset>=duration을 안전히 막는다', async () => {
  const prevWindow = globalThis.window;
  const prevFetch = globalThis.fetch;

  const sources = [];
  const gains = [];
  let throwOnStart = false;
  let mockBufferDuration = 1.0;

  class MockAudioContext {
    constructor() {
      this.state = 'running';
      this.currentTime = 10.0;
      this.destination = { id: 'dest' };
    }
    async resume() { this.state = 'running'; }
    async close() { this.state = 'closed'; }
    async decodeAudioData() { return { duration: mockBufferDuration }; }
    createGain() {
      const g = {
        gain: { value: 1, setTargetAtTime() {} },
        connect() {},
        disconnectCount: 0,
        disconnect() { this.disconnectCount += 1; },
      };
      gains.push(g);
      return g;
    }
    createBufferSource() {
      const s = {
        buffer: null,
        onended: null,
        startCalls: 0,
        disconnectCount: 0,
        connect() {},
        stop() {},
        disconnect() { this.disconnectCount += 1; },
        start() {
          this.startCalls += 1;
          if (throwOnStart) {
            throw new Error('InvalidStateError');
          }
        },
      };
      sources.push(s);
      return s;
    }
  }

  /** @type {Array<() => void>} */
  const fetchResolvers = [];
  globalThis.window = /** @type {any} */ ({ AudioContext: MockAudioContext });
  globalThis.fetch = /** @type {any} */ (() => new Promise((resolve) => {
    fetchResolvers.push(() => resolve({ ok: true, arrayBuffer: async () => new ArrayBuffer(8) }));
  }));

  try {
    const sched = createTimerAudioScheduler();
    sched.applyMix(80, false);

    // (a) playPreview 중 cancelPending() 발생 -> fetch 완료 후에도 start 0회
    const pCancel = sched.playPreview('end', 'soft-bell', false);
    await Promise.resolve();
    sched.cancelPending(true);
    fetchResolvers.shift()?.();
    await pCancel;
    assert.equal(sources.reduce((n, s) => n + s.startCalls, 0), 0);

    // (b) playPreview 중 음소거(applyMix(..., true)) 전환 -> start 0회
    const pMute = sched.playPreview('end', 'chime-rise', false);
    await Promise.resolve();
    sched.applyMix(80, true);
    fetchResolvers.shift()?.();
    await pMute;
    assert.equal(sources.reduce((n, s) => n + s.startCalls, 0), 0);

    // (c) source.start 예외 시 disconnect 호출 + activeNodeCount === 0
    sched.applyMix(80, false);
    throwOnStart = true;
    const pErr = sched.playPreview('end', 'wood-block', false);
    await Promise.resolve();
    fetchResolvers.shift()?.();
    await pErr;
    const lastSrc = sources.at(-1);
    const lastGain = gains.at(-1);
    assert.equal(lastSrc?.disconnectCount, 1);
    assert.equal(lastGain?.disconnectCount, 1);
    assert.equal(sched.activeNodeCount, 0);

    // (d) scheduleEntryAtMono에서 offsetSec >= buf.duration이면 start 미호출 및 activeNodeCount === 0
    throwOnStart = false;
    mockBufferDuration = 0.01; // 10ms 버퍼 (< clock-closeup attackOffsetMs 22.7ms)
    const pShort = sched.playPreview('tick', 'clock-closeup', false);
    await Promise.resolve();
    fetchResolvers.shift()?.();
    await pShort;
    sources.at(-1)?.onended?.();
    assert.equal(sched.activeNodeCount, 0);

    const startsBeforeShort = sources.reduce((n, s) => n + s.startCalls, 0);
    sched.scheduleEntryAtMono('tick', 'clock-closeup', 1005, 1000, 'short-tick-skip');
    assert.equal(sources.reduce((n, s) => n + s.startCalls, 0), startsBeforeShort);
    assert.equal(sched.activeNodeCount, 0);

    // (e) scheduleEntryAtMono에서도 source.start 예외 시 disconnect와 activeNodeCount === 0 보장
    throwOnStart = true;
    mockBufferDuration = 1.0;
    const pLoadLong = sched.playPreview('tick', 'quartz-soft', false);
    await Promise.resolve();
    fetchResolvers.shift()?.();
    await pLoadLong;
    sources.at(-1)?.onended?.();
    assert.equal(sched.activeNodeCount, 0);

    const beforeScheduleErr = sources.length;
    sched.scheduleEntryAtMono('tick', 'quartz-soft', 1020, 1000, 'err-tick');
    const tickSrc = sources.at(-1);
    const tickGain = gains.at(-1);
    assert.ok(sources.length > beforeScheduleErr);
    assert.equal(tickSrc?.disconnectCount, 1);
    assert.equal(tickGain?.disconnectCount, 1);
    assert.equal(sched.activeNodeCount, 0);

    sched.dispose();
  } finally {
    globalThis.window = prevWindow;
    globalThis.fetch = prevFetch;
  }
});

test('타이머 다국어 헬퍼 및 영어(en) saveError·프리셋·글꼴 라벨 정합성 검증', async () => {
  // 1) formatDurationLabel: 기본 한국어 유지 + 번역기 주입 시 영어 지원
  assert.equal(formatDurationLabel(300), '5분');
  assert.equal(formatDurationLabel(90), '1분 30초');
  const enTr = (k, params) => {
    if (k === 'timer.minUnit') return `${params?.n}m`;
    if (k === 'timer.secUnit') return `${params?.n}s`;
    if (k === 'timer.font.system') return 'System font';
    return k;
  };
  assert.equal(formatDurationLabel(300, enTr), '5m');
  assert.equal(formatDurationLabel(90, enTr), '1m 30s');
  assert.equal(formatDurationLabel(45, enTr), '45s');

  // 2) resolveWidgetHeadline: 기본 한국어 유지 + 영어 폴백 지원
  assert.equal(resolveWidgetHeadline('', ''), '집중 타이머');
  assert.equal(resolveWidgetHeadline('', '', 'Focus Timer'), 'Focus Timer');

  // 3) localizedFontLabel & WIDGET_FORM_PRESETS.labelKey
  assert.equal(localizedFontLabel(TIMER_FONT_CATALOG.system), '시스템 글꼴');
  assert.equal(localizedFontLabel(TIMER_FONT_CATALOG.system, enTr), 'System font');
  assert.equal(localizedFontLabel(TIMER_FONT_CATALOG.mono, enTr), 'IBM Plex Mono');
  for (const preset of Object.values(WIDGET_FORM_PRESETS)) {
    assert.ok(preset.label.length > 0);
    assert.match(preset.labelKey, /^timer\.widgetPreset\./);
  }

  // 4) createDisplaySyncController: 영어 모드 saveError 현지화
  const syncEn = createDisplaySyncController({
    initialState: { settingsRevision: 1, readonly: true, settings: { 'general.lang': 'en' } },
    updateSetting: async () => ({ ok: false }),
    onChange: () => {},
  });
  const rReadonly = await syncEn.updatePref('volume', 50);
  assert.equal(rReadonly.ok, false);
  assert.match(rReadonly.error ?? '', /read-only/i);

  const syncNetEn = createDisplaySyncController({
    lang: 'en',
    updateSetting: async () => {
      throw new Error('ipc failed');
    },
    onChange: () => {},
  });
  const rNet = await syncNetEn.updatePref('volume', 40);
  assert.equal(rNet.ok, false);
  assert.match(rNet.error ?? '', /communication error/i);
});

test('4상태 windowBounds 전이 및 4형태 히스테리시스 데드밴드가 오염·진동 없이 동작한다', () => {
  const tracker = createWindowModeTracker();
  tracker.recordBounds({ x: 100, y: 80, width: 560, height: 380 }, false);
  tracker.setAlwaysOnTop(false);

  // 1) Normal -> Widget -> Maximized -> Widget 복귀 시 Normal 좌표 유지
  const enterW = tracker.enterWidget('compact');
  assert.ok(enterW);
  assert.equal(tracker.state.windowMode, 'widget');
  tracker.recordBounds({ x: 200, y: 120, width: 320, height: 220 }, true);

  tracker.enterMaximized();
  assert.equal(tracker.state.windowMode, 'maximized');
  assert.equal(tracker.state.preExpandMode, 'widget');
  // Maximized 중 기록 시도는 normal/widget 경계를 덮어쓰지 않는다
  tracker.recordBounds({ x: 0, y: 25, width: 1440, height: 875 }, false);
  assert.equal(tracker.state.normalBounds.width, 560);
  assert.equal(tracker.state.widgetBounds.width, 320);

  const exMax = tracker.exitMaximized();
  assert.equal(exMax?.targetMode, 'widget');
  assert.equal(exMax?.target.width, 320);

  // 2) Widget -> Normal 복귀 시 초기 normalBounds 복원
  const exW = tracker.exitWidget();
  assert.equal(exW?.target.width, 560);
  assert.equal(exW?.target.height, 380);
  assert.equal(tracker.state.windowMode, 'normal');

  // 3) 4형태 히스테리시스: 200(strip) -> 214(strip 경계 유지) -> 225(card 전환)
  assert.equal(classifyTimerForm(420, 200), 'strip');
  assert.equal(classifyTimerForm(420, 214, 'strip'), 'strip');
  assert.equal(classifyTimerForm(420, 225, 'strip'), 'card');
  assert.equal(classifyTimerForm(300, 250), 'tile');
  assert.equal(classifyTimerForm(320, 520), 'tall');

  // 4) 2D 연속 확장 계수 (360x240=0, 1200x780=1)
  assert.equal(computeGrowFactor(360, 240), 0);
  assert.equal(computeGrowFactor(1200, 780), 1);
  assert.ok(computeGrowFactor(780, 510) > 0.45 && computeGrowFactor(780, 510) < 0.55);

  // 5) workArea=null 폴백 시 음수 좌표 모니터 창이 (0,0) 주 모니터로 송환되지 않는다
  const negRect = { x: -1200, y: 100, width: 560, height: 380 };
  assert.deepEqual(ensureRectOnScreen(negRect, null), negRect);
  assert.deepEqual(snapWindowPosition(negRect, null), negRect);
});

test('기본 창 크기는 Rust와 같고, 줄이지 않은 표준 배치로 열린다', () => {
  const rust = readFileSync(new URL('../../../../../../crates/tauri-plugin-screen-ink/src/timer.rs', import.meta.url), 'utf8');
  const constant = (name) => Number(rust.match(new RegExp(`const ${name}: f64 = ([\\d.]+);`))?.[1]);
  assert.deepEqual({ ...DEFAULT_NORMAL_BOUNDS }, { width: constant('DEFAULT_W'), height: constant('DEFAULT_H') });
  assert.equal(classifyTimerSurface(DEFAULT_NORMAL_BOUNDS.width, DEFAULT_NORMAL_BOUNDS.height).kind, 'standard');
});
