// 관리자 통계 › 도구 심층 탭 런타임 시험:
// - 12대 도구 순위를 그리고, 누르면 onSelectTool로 고른 도구를 알린다
// - 고른 도구에 맞는 세부 지표만 세부 실행 내역에 나온다(캡처 3종은 지표 앞머리로 나눔)
// - 캡처 퍼널 비율·취소 구간·기능 활용 칩, 칠판 평균 페이지 기본값
// - 보조 조회가 실패하면 그 자리에만 다시 불러오기 단추가 나온다
// - 세부 지표 이름표(분류별 규칙, 모르는 값은 원래 값 + isUnknown)와 영어 전환
import { fireEvent, render, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, expect, test, vi } from 'vitest';
import ToolsTab from '../lib/components/adminStats/ToolsTab.svelte';
import { detailCategoryLabel, detailLabel, toolMeta } from '../lib/components/adminStats/labels/detail.js';
import { locale } from '../lib/i18n/index.svelte.js';
import { TOOL_IDS } from '../lib/models/adminStats.js';

afterEach(() => {
  locale.lang = 'ko';
});

const FA = {
  captureAnnotated: 7,
  captureMosaic: 3,
  captureScale1x: 2,
  captureMagnetOff: 1,
  drawKept: 5,
  drawShapeAuto: 4,
  drawSuggestAccepted: 2,
  drawSuggestRejected: 1,
  zoomToDraw: 6,
  zoomLocked: 2,
  zoomMinimapOn: 9,
  boardSwitchedTemplates: 3,
  boardReturnedToScreen: 8,
  boardAvgPages: 0,
};

/** 손으로 만든 최소 자료(도구 순위는 모델처럼 12종을 다 채운다) */
function makeData(over = {}) {
  const seen = { draw: { minutes: 60, installDays: 4 }, capture_region: { minutes: 30, installDays: 2 } };
  const tools = TOOL_IDS.map((key) => ({ key, minutes: seen[key]?.minutes ?? 0, installDays: seen[key]?.installDays ?? 0 })).sort(
    (a, b) => b.minutes - a.minutes,
  );
  return /** @type {any} */ ({
    sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'ok', site: 'ok' },
    tools,
    toolDetails: [
      { category: 'capture', metric: 'region:copy:png:annot', count: 12, installDays: 3 },
      { category: 'capture', metric: 'quick:active:screen', count: 5, installDays: 2 },
      { category: 'capture', metric: 'annot:arrow,pen', count: 4, installDays: 1 },
      { category: 'draw', metric: 'hotkey:strokes=6_20:auto_shape:kept', count: 9, installDays: 4 },
      { category: 'update', metric: 'install_failed:win-store:E42', count: 1, installDays: 1 },
    ],
    captureFunnel: {
      started: 20,
      completed: 16,
      cancelled: 3,
      restored: 1,
      cancelBuckets: [
        { bucket: '0-3s', hadAnnot: false, count: 2 },
        { bucket: '10s+', hadAnnot: true, count: 1 },
      ],
    },
    featureAdoptions: FA,
    ...over,
  });
}

function mount(props = {}) {
  const onSelectTool = vi.fn();
  const onRetrySection = vi.fn();
  const r = render(ToolsTab, { props: { data: makeData(), selectedTool: 'capture_region', onSelectTool, onRetrySection, ...props } });
  const inspector = () => within(r.getByRole('complementary'));
  return { ...r, onSelectTool, onRetrySection, inspector };
}

test('12대 도구 순위를 그리고 누르면 고른 도구 id를 알린다', async () => {
  const { getAllByRole, getAllByText, onSelectTool } = mount();
  const buttons = getAllByRole('button');
  expect(buttons.length).toBe(12);
  expect(buttons[0].textContent).toContain('화면 판서');
  expect(buttons[0].textContent).toContain('60분');
  expect(buttons[0].textContent).toContain('4설치·일');
  expect(getAllByText('미관측').length).toBe(10);
  // 고른 도구(스마트 캡처)만 눌린 상태
  expect(buttons.filter((b) => b.getAttribute('aria-pressed') === 'true').map((b) => b.textContent)).toEqual([
    expect.stringContaining('스마트 캡처'),
  ]);
  await fireEvent.click(buttons[0]);
  expect(onSelectTool).toHaveBeenCalledWith('draw');
});

test('스마트 캡처를 고르면 퍼널·취소 구간·기능 칩과 범위 캡처 세부만 보인다', () => {
  const { inspector } = mount();
  const box = inspector();
  expect(box.getByText('스마트 캡처', { selector: 'h2' })).toBeTruthy();
  expect(box.getByText('범위·지연 캡처, 돋보기 색상 추출, 모자이크/자석')).toBeTruthy();
  expect(box.getByText('30분')).toBeTruthy();
  expect(box.getByText('완료 (80%)')).toBeTruthy();
  expect(box.getByText('취소 (15%)')).toBeTruthy();
  expect(box.getByText('되살리기 복원')).toBeTruthy();
  expect(box.getByText('16건')).toBeTruthy();
  expect(box.getByText(/취소 10s\+\(주석있음\)/)).toBeTruthy();
  expect(box.getByText('1x 원본배율').querySelector('strong')?.textContent).toBe('2');
  // 세부 실행 내역: 범위 캡처만(빠른·주석 캡처 지표는 빠짐)
  const list = box.getByRole('list');
  const items = within(list).getAllByRole('listitem');
  expect(items.length).toBe(1);
  expect(items[0].textContent).toContain('범위 캡처 · 클립보드 복사 (PNG) · 주석');
  expect(items[0].textContent).toContain('12회');
  expect(items[0].getAttribute('title')).toBe('region:copy:png:annot');
});

test('빠른 캡처는 quick: 지표만, 칠판은 평균 페이지 기본 1p, 세부가 없으면 안내', () => {
  const quick = mount({ selectedTool: 'capture_quick' });
  const items = within(quick.inspector().getByRole('list')).getAllByRole('listitem');
  expect(items.map((li) => li.querySelector('.tools-detail-name')?.textContent)).toEqual(['빠른 캡처 · 활성 창 (폴백:screen)']);
  quick.unmount();

  const board = mount({ selectedTool: 'board' });
  const box = board.inspector();
  expect(box.getByText('칠판 활용 요약')).toBeTruthy();
  expect(box.getByText('1p')).toBeTruthy();
  expect(box.queryByText('캡처 시작 → 완료/취소 퍼널')).toBeNull();
  expect(box.getByText('이 도구의 세부 워크플로 이벤트가 아직 없습니다.')).toBeTruthy();
});

test('모르는 도구 id면 첫 도구(스마트 캡처)를 보여 준다', () => {
  const { inspector } = mount({ selectedTool: 'nope' });
  expect(inspector().getByText('스마트 캡처', { selector: 'h2' })).toBeTruthy();
});

test('전체 세부 워크플로는 분류별로 묶고 분류 이름을 붙인다', () => {
  const { getByText } = mount();
  expect(getByText('스마트 · 빠른 · 주석 캡처')).toBeTruthy();
  expect(getByText('화면 판서 세션')).toBeTruthy();
  expect(getByText('인앱 업데이트 흐름')).toBeTruthy();
  expect(getByText('단축키 판서 · 6_20획 (도형 자동보정, 보관됨)')).toBeTruthy();
  expect(getByText('캡처 주석 · 화살표 + 펜')).toBeTruthy();
});

test('세부 워크플로·퍼널 조회가 실패하면 그 자리에만 다시 불러오기를 보여 준다', async () => {
  const data = makeData({
    sections: { hourly: 'ok', workflowDetails: 'error', uxAndRelease: 'error', site: 'ok' },
    sectionErrors: { workflowDetails: { code: 'TIMEOUT', message: '세부 조회 시간 초과', retryable: true } },
    toolDetails: [],
    featureAdoptions: null,
  });
  const { getAllByText, inspector, onRetrySection, rerender } = mount({ data });
  expect(getAllByText('세부 조회 시간 초과').length).toBe(2);
  const retry = inspector().getAllByRole('button');
  expect(retry.length).toBe(2);
  expect(inspector().queryByText('완료 (80%)')).toBeNull();
  await fireEvent.click(retry[0]);
  expect(onRetrySection).toHaveBeenCalledWith('uxAndRelease');
  await fireEvent.click(retry[1]);
  expect(onRetrySection).toHaveBeenCalledWith('workflowDetails');

  await rerender({ retrying: true });
  for (const b of inspector().getAllByRole('button')) expect(/** @type {HTMLButtonElement} */ (b).disabled).toBe(true);
});

test('세부 지표 이름표: 분류별 규칙과 모르는 값', () => {
  expect(detailLabel('capture', 'delay:both:jpg')).toEqual({ label: '지연 캡처 · 복사+저장 (JPG)', raw: 'delay:both:jpg', isUnknown: false });
  expect(detailLabel('capture', 'region:weird:png').isUnknown).toBe(true);
  expect(detailLabel('capture', 'quick:pick:blocked').label).toBe('빠른 캡처 · 창 선택 (보호창 차단)');
  expect(detailLabel('capture', 'color:copy_pixel:rgb').label).toBe('색상 스포이드 · 픽셀 색상 복사 (RGB)');
  expect(detailLabel('capture', 'restored').label).toBe('취소된 캡처 되살리기');
  expect(detailLabel('capture_toast', 'save_as:override').label).toBe('결과 카드 → 다른 이름으로 저장 (일회성 옵션 변경)');
  expect(detailLabel('capture_toast', 'share')).toMatchObject({ label: '결과 카드 · share', isUnknown: true });
  expect(detailLabel('draw', 'export:save').label).toBe('판서 내보내기 · 파일 저장');
  expect(detailLabel('draw', 'restore:session').label).toBe('판서 세션 복원 (세션 내)');
  expect(detailLabel('board', 'tpl:black-grid:switched').label).toBe('칠판 · 모눈 칠판 · 템플릿 전환');
  expect(detailLabel('live_zoom', 'scale:2x_4x:to_draw:locked').label).toBe('최대 2x~4x · 판서 전환 · 화면 잠금');
  expect(detailLabel('pin', 'act:hide_all').label).toBe('모든 핀 숨기기');
  expect(detailLabel('pin', 'text:frosted-tahoe').label).toBe('텍스트 핀 · 프로스티드 타호');
  expect(detailLabel('pin', 'sticker:paper').label).toBe('sticker 핀 · 페이퍼');
  expect(detailLabel('topmost', 'unpin_all:tray').label).toBe('전체 고정 해제 (트레이 메뉴)');
  expect(detailLabel('timer', 'win:capture_exclude_on').label).toBe('캡처 제외 켜기');
  expect(detailLabel('timer', 'stopwatch:aperture:lap').label).toBe('스톱워치 (aperture) · 랩 기록');
  expect(detailLabel('record', 'started:window:high').label).toBe('녹화 시작 · window (high)');
  expect(detailLabel('record', '30s_1m:user').label).toBe('녹화 완료 · 30s_1m (user)');
  expect(detailLabel('update', 'snoozed:mac-app').label).toBe('나중에 알림 · macOS 앱');
  expect(detailLabel('update', 'check:win-store')).toMatchObject({ label: 'check · Microsoft Store', isUnknown: true });
  expect(detailLabel('mystery', 'a:b')).toEqual({ label: 'a:b', raw: 'a:b', isUnknown: true });
  expect(detailCategoryLabel('live_zoom')).toBe('실시간 확대');
  expect(detailCategoryLabel('mystery')).toBe('mystery');
  expect(toolMeta('system_ui')).toMatchObject({ name: '설정·도움말·업데이트', detailCategory: 'update' });
  expect(toolMeta('nope')).toBeNull();
});

test('영어로 바꾸면 이름표와 화면 문구가 따라 바뀐다', async () => {
  const { getByText, inspector } = mount();
  locale.lang = 'en';
  await tick();
  expect(getByText('Usage of the 12 tools')).toBeTruthy();
  expect(inspector().getByText('Completed (80%)')).toBeTruthy();
  expect(detailLabel('board', 'tpl:green').label).toBe('Board · Green chalkboard');
  expect(detailLabel('draw', 'hotkey:strokes=3').label).toBe('Shortcut drawing · 3 strokes');
});
