// 사용 통계 › 온보딩·UX·설정 탭 런타임 시험:
// - 네 표(온보딩 퍼널·설정 TOP 15·화면 열람 TOP 20·단축키)를 이름표로 그린다
// - 퍼널 막대는 가장 많은 단계 대비 비율(최소 4%)
// - 섹션 조회가 실패하면 그 섹션만 다시 불러오기를 부른다
// - 비어 있으면 표마다 안내 문구, 영어로 바꾸면 이름표도 영어
import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import UxTab from '../lib/components/adminStats/UxTab.svelte';
import { settingKeyLabel, surfaceLabel } from '../lib/components/adminStats/labels/ux.js';
import { setLang } from '../lib/i18n/index.svelte.js';

afterEach(() => setLang('ko'));

/** 탭이 읽는 필드만 채운 자료 */
function makeData(/** @type {Record<string, unknown>} */ over = {}) {
  return /** @type {any} */ ({
    sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'ok' },
    onboardingSteps: [
      { step: 'welcome', count: 40, installDays: 30 },
      { step: 'capture', count: 12, installDays: 10 },
      { step: 'completed', count: 1, installDays: 1 },
      { step: 'mystery_step', count: 0, installDays: 0 },
    ],
    settingsActions: [
      { action: 'reset_all', settingKey: '', count: 9, installDays: 3 },
      { action: 'updated', settingKey: 'record.fps', count: 7, installDays: 2 },
      { action: 'updated', settingKey: 'brand.newKey', count: 1234, installDays: 1 },
    ],
    uiSurfaces: [
      { surface: 'settings_tab', key: 'draw', count: 20, installDays: 8 },
      { surface: 'help_guide', key: 'live_zoom', count: 5, installDays: 4 },
      { surface: 'cheatsheet', key: 'default', count: 3, installDays: 2 },
      { surface: 'odd_surface', key: 'x1', count: 1, installDays: 1 },
    ],
    shortcutActions: [
      { event: 'shortcut_pdf_exported', detail: 'pdf', count: 4, installDays: 2 },
      { event: 'hotkeys_paused_toggled', detail: 'paused:on', count: 3, installDays: 2 },
      { event: 'hotkeys_paused_toggled', detail: 'paused:off', count: 2, installDays: 1 },
      { event: 'shortcut_changed', detail: 'changed:fkey_verify', count: 2, installDays: 1 },
      { event: 'shortcut_changed', detail: 'changed:swap', count: 1, installDays: 1 },
    ],
    ...over,
  });
}

/** @param {Element | null | undefined} el */
const rowText = (el) => el?.textContent?.replace(/\s+/g, ' ').trim();
/** 한 줄의 칸 글 목록 @param {Element | null | undefined} tr */
const cells = (tr) => [...(tr?.querySelectorAll('td') ?? [])].map(rowText);

test('온보딩 단계는 이름표·횟수·설치·일과 최대 단계 대비 막대로 그린다', () => {
  const { container, getByText } = render(UxTab, { props: { data: makeData() } });
  const rows = [...container.querySelectorAll('.ux-funnel li')];
  expect(rows.map((li) => rowText(li.querySelector('.ux-funnel-head span')))).toEqual([
    '1. 시작 안내',
    '2. 캡처 체험',
    '온보딩 최종 완료',
    'mystery_step',
  ]);
  expect(rowText(rows[1].querySelector('strong'))).toBe('12회 · 10설치·일');
  const widths = rows.map((li) => /** @type {HTMLElement} */ (li.querySelector('.ink-stats-fill')).style.width);
  // 40 → 100%, 12/40 = 30%, 1/40 → 3%는 최소 4%, 0 → 4%
  expect(widths).toEqual(['100%', '30%', '4%', '4%']);
  expect(getByText('온보딩 단계별 퍼널')).toBeTruthy();
});

test('설정 표는 동작·알려진 키는 이름표로, 모르는 키는 원래 값으로, 위에서 15개만 보인다', () => {
  const many = Array.from({ length: 16 }, (_, i) => ({ action: 'updated', settingKey: `k.n${i}`, count: 100 - i, installDays: 1 }));
  const { container, getByText, getAllByText } = render(UxTab, { props: { data: makeData() } });
  expect(getByText('모든 설정 초기화')).toBeTruthy();
  const fps = getByText('녹화 프레임(FPS)').closest('td');
  expect(fps?.getAttribute('title')).toBe('record.fps');
  expect(rowText(fps)).toBe('녹화 프레임(FPS) record.fps');
  // 모르는 키는 이름표 자리와 원래 값 자리 둘 다 키
  expect(getAllByText('brand.newKey').length).toBe(2);
  const tbl = container.querySelectorAll('table.ink-stats-tbl')[0];
  expect(cells(tbl.querySelector('tbody tr:last-child'))).toEqual(['brand.newKey brand.newKey', '1', '1,234회']);

  const big = render(UxTab, { props: { data: makeData({ settingsActions: many }) } });
  const bodyRows = big.container.querySelectorAll('table.ink-stats-tbl')[0].querySelectorAll('tbody tr');
  expect(bodyRows.length).toBe(15);
  expect(big.queryAllByText('k.n15').length).toBe(0);
});

test('화면 열람은 설정 탭·도움말 가이드에 탭·도구 이름을 붙이고, 기본 키는 화면 이름만', () => {
  const { container } = render(UxTab, { props: { data: makeData() } });
  const tbl = container.querySelectorAll('table.ink-stats-tbl')[1];
  const names = [...tbl.querySelectorAll('tbody td.is-text')].map((td) => rowText(td));
  expect(names).toEqual(['설정 탭 · 판서·칠판', '도움말 가이드 · 실시간 확대', '단축키 치트시트', 'odd_surface · x1']);
  expect(cells(tbl.querySelector('tbody tr'))).toEqual(['설정 탭 · 판서·칠판', '8', '20회']);

  const many = Array.from({ length: 21 }, (_, i) => ({ surface: 'settings_tab', key: `t${i}`, count: 50 - i, installDays: 1 }));
  const big = render(UxTab, { props: { data: makeData({ uiSurfaces: many }) } });
  expect(big.container.querySelectorAll('table.ink-stats-tbl')[1].querySelectorAll('tbody tr').length).toBe(20);
});

test('단축키 표는 PDF·일시정지 켜기/끄기·변경 종류를 이름으로, 모르는 종류는 괄호에 넣는다', () => {
  const { container } = render(UxTab, { props: { data: makeData() } });
  const tbl = container.querySelectorAll('table.ink-stats-tbl')[2];
  const names = [...tbl.querySelectorAll('tbody td.is-text')].map((td) => rowText(td));
  expect(names).toEqual([
    '단축키 치트시트 PDF 내보내기',
    '전역 단축키 일시정지 켜기',
    '전역 단축키 일시정지 끄기',
    '기능키(F1~F12) 충돌/검증',
    '단축키 변경 (swap)',
  ]);
});

test('섹션 조회가 실패하면 표 대신 안내와 이 섹션만 다시 불러오기를 보여 준다', async () => {
  const onRetrySection = vi.fn();
  const data = makeData({
    sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'error' },
    sectionErrors: { uxAndRelease: { code: 'TIMEOUT', message: '조회 시간이 지났어요', retryable: true } },
  });
  const { getByText, getByRole, queryByText, container } = render(UxTab, { props: { data, onRetrySection } });
  expect(getByText('조회 시간이 지났어요')).toBeTruthy();
  expect(queryByText('온보딩 단계별 퍼널')).toBeNull();
  expect(container.querySelector('table')).toBeNull();
  await fireEvent.click(getByRole('button'));
  expect(onRetrySection).toHaveBeenCalledWith('uxAndRelease');

  const busy = render(UxTab, { props: { data, onRetrySection, retrying: true } });
  expect(/** @type {HTMLButtonElement} */ (busy.container.querySelector('button')).disabled).toBe(true);
});

test('지연된 결과(stale)는 실패가 아니라 그대로 그린다', () => {
  const data = makeData({ sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'stale' } });
  const { getByText } = render(UxTab, { props: { data } });
  expect(getByText('1. 시작 안내')).toBeTruthy();
});

test('자료가 비면 표마다 안내 문구를 보여 준다', () => {
  const data = makeData({ onboardingSteps: [], settingsActions: [], uiSurfaces: [], shortcutActions: [] });
  const { getByText, container } = render(UxTab, { props: { data } });
  expect(getByText('선택 기간에 온보딩 진행 이벤트가 없습니다.')).toBeTruthy();
  expect(getByText('선택 기간에 설정 변경 기록이 없습니다.')).toBeTruthy();
  expect(getByText('선택 기간에 UI 화면 열람 기록이 없습니다.')).toBeTruthy();
  expect(getByText('선택 기간에 단축키 관련 변경 기록이 없습니다.')).toBeTruthy();
  expect(container.querySelector('table')).toBeNull();
});

test('영어로 바꾸면 제목·이름표·횟수도 영어로 그린다', () => {
  setLang('en');
  const { getByText, container } = render(UxTab, { props: { data: makeData() } });
  expect(getByText('Onboarding funnel by step')).toBeTruthy();
  expect(getByText('1. Welcome')).toBeTruthy();
  expect(getByText('Reset all settings')).toBeTruthy();
  expect(getByText('Settings tab · Draw & Board')).toBeTruthy();
  expect(getByText('Pause global shortcuts')).toBeTruthy();
  const shortcutRow = container.querySelectorAll('table.ink-stats-tbl')[2].querySelector('tbody tr');
  expect(cells(shortcutRow)).toEqual(['Export shortcut cheat sheet as PDF', '2', '4']);
});

test('이름표 함수: 모르는 키 표시, 키가 비면 동작 이름', () => {
  expect(settingKeyLabel('updated', 'zoom.minimap')).toEqual({ label: '확대 미니맵 표시', isUnknown: false });
  expect(settingKeyLabel('diag_zip', '')).toEqual({ label: '진단 정보 ZIP 내보내기', isUnknown: false });
  expect(settingKeyLabel('updated', 'zoom_minimap')).toEqual({ label: 'zoom_minimap', isUnknown: true });
  expect(settingKeyLabel('toggled', '')).toEqual({ label: 'toggled', isUnknown: true });
  expect(surfaceLabel('help_guide', 'help')).toBe('도움말 가이드 · 도움말');
  expect(surfaceLabel('help_guide', 'mystery')).toBe('도움말 가이드 · mystery');
  expect(surfaceLabel('settings_search', '')).toBe('설정 검색');
});
