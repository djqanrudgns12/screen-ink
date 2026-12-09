import { test } from 'node:test';
import assert from 'node:assert/strict';
import { computePopoverFit } from './popoverFit.js';

test('computePopoverFit: 기본 카드 크기를 올림 정수로 맞추고 여백을 더하지 않는다', () => {
  assert.deepEqual(
    computePopoverFit({
      cardWidth: 236,
      cardHeight: 293.4,
      bodyScrollHeight: 204,
      bodyClientHeight: 204,
      availWidth: 1920,
      availHeight: 1032,
    }),
    { width: 236, height: 294, capped: false },
  );
});

test('computePopoverFit: 짧은 작업 영역에서는 상한 높이와 스크롤 모드를 켠다', () => {
  assert.deepEqual(
    computePopoverFit({
      cardWidth: 236,
      cardHeight: 438,
      bodyScrollHeight: 280,
      bodyClientHeight: 280,
      availWidth: 1920,
      availHeight: 360,
    }),
    { width: 236, height: 344, capped: true },
  );
});

test('computePopoverFit: 상한 1~6px 초과 경계에서 히스테리시스로 진동하지 않고 항목 감소 시 복구한다', () => {
  // maxH = 344px. 1~4px 초과(345..348)로 상한에 들어간 뒤 flex/서브픽셀로 naturalH=344까지 줄어도 capped 유지
  const over1 = computePopoverFit({
    cardWidth: 236,
    cardHeight: 344,
    bodyScrollHeight: 187,
    bodyClientHeight: 186,
    availHeight: 360,
    wasCapped: false,
  });
  assert.deepEqual(over1, { width: 236, height: 344, capped: true });

  const borderStay = computePopoverFit({
    cardWidth: 236,
    cardHeight: 344,
    bodyScrollHeight: 186,
    bodyClientHeight: 186,
    availHeight: 360,
    wasCapped: true,
  });
  assert.deepEqual(borderStay, { width: 236, height: 344, capped: true });

  // 상한에서 6px 이상 여유 있게 줄어들면(300 <= 344 - 4) capped가 안정적으로 해제된다
  assert.deepEqual(
    computePopoverFit({
      cardWidth: 236,
      cardHeight: 300,
      bodyScrollHeight: 142,
      bodyClientHeight: 142,
      availHeight: 360,
      wasCapped: true,
    }),
    { width: 236, height: 300, capped: false },
  );
});

test('computePopoverFit: 매우 좁은 작업 영역(200x180)에서도 작업 영역을 넘지 않게 제한한다', () => {
  const fit = computePopoverFit({
    cardWidth: 236,
    cardHeight: 294,
    bodyScrollHeight: 204,
    bodyClientHeight: 204,
    availWidth: 200,
    availHeight: 180,
  });
  assert.ok(fit);
  assert.ok(fit.width <= 200 && fit.width === 184, `width=${fit.width}`);
  assert.ok(fit.height <= 180 && fit.height === 180, `height=${fit.height}`);
  assert.equal(fit.capped, true);
});

test('computePopoverFit: 유효하지 않은 치수는 null을 반환한다', () => {
  assert.equal(computePopoverFit(null), null);
  assert.equal(computePopoverFit({ cardWidth: 0, cardHeight: 294 }), null);
  assert.equal(computePopoverFit({ cardWidth: 236, cardHeight: -1 }), null);
  assert.equal(computePopoverFit({ cardWidth: NaN, cardHeight: 294 }), null);
});

test('좁아진 뷰포트에서 다시 열어도 트레이 메뉴의 설계 폭을 복구하며 large 배율을 반영한다', () => {
  const fit = computePopoverFit({ cardWidth: 60, cardHeight: 294, availWidth: 1920 });
  assert.deepEqual(fit, { width: 236, height: 294, capped: false });
  const largeFit = computePopoverFit({ cardWidth: 200, cardHeight: 322, baseWidth: 256, availWidth: 1920 });
  assert.deepEqual(largeFit, { width: 256, height: 322, capped: false });
});

test('웹뷰 배율이 바뀌어도 236 CSS px 메뉴 전체가 들어가는 물리 크기를 요청한다', () => {
  for (const [dpr, width, height] of [
    [1, 236, 294], [1.25, 295, 368], [1.5, 354, 441], [1.75, 413, 515], [2, 472, 588],
  ]) {
    const fit = computePopoverFit({ cardWidth: 236, cardHeight: 294, availWidth: 1280, dpr });
    assert.deepEqual(fit, { width, height, capped: false }, `웹뷰 배율 ${dpr}`);
  }
});
