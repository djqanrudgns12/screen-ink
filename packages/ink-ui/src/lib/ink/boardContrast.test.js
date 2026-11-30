import test from 'node:test';
import assert from 'node:assert/strict';
import { INK_COLORS } from '../models/palette.js';
import { BOARD_TEMPLATES } from './boardTemplates.js';
import {
  MIN_MARKER_COLOR_DISTANCE,
  MIN_MARKER_INK_CONTRAST,
  MIN_MARKER_VISIBILITY,
  MIN_PEN_CONTRAST,
  blendSourceOver,
  contrastRatio,
  pickSmartInkColor,
  resolveBoardInkColor,
  selectionColorForBoard,
  srgbColorDistance,
} from './boardContrast.js';

test('10종 × 16색 × 4용도(640조합) 대비율 >= 3.0 및 형광펜/선택색 기준 통과', () => {
  let combos = 0;
  for (const tpl of BOARD_TEMPLATES) {
    assert.ok(contrastRatio(selectionColorForBoard(tpl.id), tpl.fallbackHex) >= MIN_PEN_CONTRAST, tpl.id);
    for (const c of tpl.recommendedPalette) {
      assert.ok(contrastRatio(INK_COLORS[c], tpl.fallbackHex) >= MIN_PEN_CONTRAST, `${tpl.id}:${c}`);
    }
    const mBlended = blendSourceOver(INK_COLORS[tpl.recommendedMarkerColor], tpl.fallbackHex, tpl.markerAlpha);
    const inkCr = contrastRatio(INK_COLORS[tpl.recommendedColor], mBlended);
    const visCr = contrastRatio(mBlended, tpl.fallbackHex);
    const dist = srgbColorDistance(mBlended, tpl.fallbackHex);
    assert.ok(inkCr >= MIN_MARKER_INK_CONTRAST, `${tpl.id} marker inkCr=${inkCr}`);
    assert.ok(visCr >= MIN_MARKER_VISIBILITY, `${tpl.id} marker visCr=${visCr}`);
    assert.ok(dist >= MIN_MARKER_COLOR_DISTANCE, `${tpl.id} marker dist=${dist}`);

    for (const code of Object.keys(INK_COLORS)) {
      for (const tool of ['pen', 'shape', 'text', 'cursor']) {
        combos++;
        const resolved = resolveBoardInkColor(code, tpl.id, { tool });
        const cr = contrastRatio(resolved, tpl.fallbackHex);
        assert.ok(cr >= MIN_PEN_CONTRAST, `${tpl.id} ${code} ${tool} -> ${resolved} (${cr})`);
      }
    }
  }
  assert.equal(combos, 640);
});

test('pickSmartInkColor는 사용자 선택 보존 및 저대비 자동 전환을 정확히 판정한다', () => {
  // 초기 자동 선택
  assert.deepEqual(pickSmartInkColor({ background: 'white-dot', tool: 'pen', drawColor: 'R' }), {
    color: 'K',
    adjustedFrom: null,
  });
  assert.deepEqual(pickSmartInkColor({ background: 'green-chalk', tool: 'pen', drawColor: 'R' }), {
    color: 'W',
    adjustedFrom: null,
  });
  // 고대비 사용자 색 존중
  assert.deepEqual(
    pickSmartInkColor({ background: 'white-dot', tool: 'pen', userPenColor: 'NV', drawColor: 'R' }),
    { color: 'NV', adjustedFrom: null },
  );
  // 저대비 사용자 색 자동 구제 (남색 NV를 다크 보드로 옮김)
  assert.deepEqual(
    pickSmartInkColor({ background: 'black-slate', tool: 'pen', userPenColor: 'NV', drawColor: 'R' }),
    { color: 'W', adjustedFrom: 'NV' },
  );
  // 형광펜 모드에서 검정/흰색 유입 차단
  assert.deepEqual(
    pickSmartInkColor({ background: 'green-chalk', tool: 'marker', userMarkerColor: 'K', drawColor: 'R' }),
    { color: 'Y', adjustedFrom: 'K' },
  );
  // autoInkColor=false 시 drawColor/userPenColor 유지
  assert.deepEqual(
    pickSmartInkColor({ background: 'green-chalk', tool: 'pen', drawColor: 'B', autoInkColor: false }),
    { color: 'B', adjustedFrom: null },
  );
});
