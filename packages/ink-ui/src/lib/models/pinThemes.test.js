import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_PIN_KIND_THEMES,
  DEFAULT_PIN_MIX_POOL,
  DEFAULT_PIN_THEME,
  PIN_MIX_PRESETS,
  PIN_SAMPLE_COLOR,
  PIN_THEMES,
  PIN_THEME_IDS,
  isValidPinTheme,
  normalizeImageFrame,
  normalizeKindThemes,
  normalizeMixPool,
  normalizePinTheme,
  normalizeThemeMode,
  resolveEffectiveImageFrame,
  themeI18nKey,
  toggleMixPoolItem,
} from './pinThemes.js';

test('확정 7종 테마(01, 02, 03, 05, 06, 07, 10)만 포함하고 미선정 3종은 거부한다', () => {
  assert.deepEqual(
    PIN_THEMES.map((t) => `${t.num}:${t.id}`),
    [
      '01:frosted-tahoe',
      '02:obsidian-glass',
      '03:butter-note',
      '05:mist-slate',
      '06:studio-window',
      '07:sage-botanical',
      '10:lavender-mist',
    ],
  );
  assert.equal(PIN_THEME_IDS.length, 7);
  for (const t of PIN_THEMES) {
    assert.match(t.i18nKey, /^[a-z][a-zA-Z0-9]+$/);
    assert.equal(themeI18nKey(t.id), t.i18nKey);
  }
  assert.ok(PIN_SAMPLE_COLOR.hex.startsWith('#'));
  for (const excluded of ['graphite-paper', 'ink-editorial', 'mono-terminal', 'unknown']) {
    assert.equal(isValidPinTheme(excluded), false);
    assert.equal(normalizePinTheme(excluded), DEFAULT_PIN_THEME);
  }
});

test('혼합 풀 정규화와 3종 프리셋 및 최소 1개 가드를 검증한다', () => {
  assert.deepEqual(PIN_MIX_PRESETS.pastel4, DEFAULT_PIN_MIX_POOL);
  assert.equal(PIN_MIX_PRESETS.light6.length, 6);
  assert.equal(PIN_MIX_PRESETS.light6.includes('obsidian-glass'), false);
  assert.equal(PIN_MIX_PRESETS.all7.length, 7);

  assert.deepEqual(
    normalizeMixPool(['obsidian-glass', 'ink-editorial', 'obsidian-glass', 'butter-note']),
    ['obsidian-glass', 'butter-note'],
  );
  assert.deepEqual(normalizeMixPool(['ink-editorial'], 'sage-botanical'), ['sage-botanical']);

  const added = toggleMixPoolItem(['butter-note'], 'sage-botanical');
  assert.equal(added.blocked, false);
  assert.deepEqual(added.pool, ['butter-note', 'sage-botanical']);

  const removed = toggleMixPoolItem(['butter-note', 'sage-botanical'], 'butter-note');
  assert.equal(removed.blocked, false);
  assert.deepEqual(removed.pool, ['sage-botanical']);

  const blocked = toggleMixPoolItem(['sage-botanical'], 'sage-botanical');
  assert.equal(blocked.blocked, true);
  assert.deepEqual(blocked.pool, ['sage-botanical']);
});

test('종류별 테마·모드·이미지 프레임 실효 해석을 검증한다', () => {
  assert.deepEqual(normalizeKindThemes({ text: 'ink-editorial', image: 'obsidian-glass' }), {
    text: DEFAULT_PIN_KIND_THEMES.text,
    image: 'obsidian-glass',
    color: DEFAULT_PIN_KIND_THEMES.color,
  });
  assert.equal(normalizeThemeMode('mix-sequential'), 'mix-sequential');
  assert.equal(normalizeThemeMode('invalid'), 'single');
  assert.equal(normalizeImageFrame('none'), 'none');
  assert.equal(normalizeImageFrame('bad'), 'auto');

  assert.equal(resolveEffectiveImageFrame('frosted-tahoe', 'auto'), 'auto');
  assert.equal(resolveEffectiveImageFrame('studio-window', 'auto'), 'theme');
  assert.equal(resolveEffectiveImageFrame('studio-window', 'none'), 'none');
  assert.equal(resolveEffectiveImageFrame('butter-note', 'theme'), 'theme');
});
