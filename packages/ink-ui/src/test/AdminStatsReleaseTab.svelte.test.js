// 사용 통계 › 배포·업데이트 탭 런타임 시험:
// - 버전 비중·표, 유효한 버전만 '필터' 단추(누르면 onSelectVersion)
// - 채널·OS·Arch 이름표(모르는 값은 '미확인')
// - 버전 전환(빈 이전 버전은 신규 설치), 업데이트 퍼널(동작별 합계·최대 대비 폭·0회 단계 숨김)
// - 보조 조회 실패면 두 칸 모두 다시 불러오기 안내, 비었으면 빈 안내
import { fireEvent, render } from '@testing-library/svelte';
import { afterEach, expect, test, vi } from 'vitest';
import ReleaseTab from '../lib/components/adminStats/ReleaseTab.svelte';
import { setLang } from '../lib/i18n/index.svelte.js';

afterEach(() => setLang('ko'));

/** @param {Record<string, any>} [over] */
function makeData(over = {}) {
  return /** @type {any} */ ({
    sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'ok', site: 'ok' },
    versions: [
      { key: '1.9.9', minutes: 300, installDays: 12 },
      { key: '1.9.8', minutes: 100, installDays: 4 },
      { key: 'unknown', minutes: 0, installDays: 1 },
    ],
    channels: [
      { key: 'mac-app:macos:aarch64', channel: 'mac-app', os: 'macos', arch: 'aarch64', minutes: 1500, installDays: 3 },
      { key: 'win-store:windows:x86_64', channel: 'win-store', os: 'windows', arch: 'x86_64', minutes: 250, installDays: 9 },
      { key: 'unknown:unknown:unknown', channel: 'unknown', os: 'unknown', arch: 'unknown', minutes: 5, installDays: 1 },
    ],
    versionUpgrades: [
      { prevVersion: '1.9.8', appVersion: '1.9.9', count: 7, installDays: 5 },
      { prevVersion: '', appVersion: '1.9.9', count: 3, installDays: 3 },
    ],
    updateActions: [
      { action: 'popup_shown', updateChannel: 'win-nsis', errorCode: '', count: 70, installDays: 10 },
      { action: 'install_started', updateChannel: 'win-nsis', errorCode: '', count: 50, installDays: 8 },
      { action: 'popup_shown', updateChannel: 'mac-app', errorCode: '', count: 30, installDays: 4 },
      { action: 'weird_action', updateChannel: 'unknown', errorCode: 'E42', count: 2, installDays: 1 },
      { action: 'snoozed', updateChannel: 'win-nsis', errorCode: '', count: 1, installDays: 1 },
    ],
    updateMetrics: {
      launched: 20,
      launchedV2: 16,
      launchedLegacy: 4,
      verified: 15,
      failed: 2,
      verifiedRate: 75,
      failedRate: 10,
      prefetchReady: 12,
      deferReasons: [{ reason: 'fullscreen', count: 8, installDays: 6 }],
      resumeWaits: [{ bucket: 'lt1m', count: 5, installDays: 4 }],
      storeActions: [{ action: 'store_update_available', count: 9, installDays: 8 }],
    },
    ...over,
  });
}

/** @param {Record<string, any>} [props] */
function mount(props = {}) {
  const onSelectVersion = vi.fn();
  const onRetrySection = vi.fn();
  const r = render(ReleaseTab, { props: { data: makeData(), onSelectVersion, onRetrySection, ...props } });
  return { ...r, onSelectVersion, onRetrySection };
}

/** 표 한 줄의 칸 글자들 */
function cells(/** @type {Element} */ tr) {
  return [...tr.querySelectorAll('td')].map((td) => td.textContent?.replace(/\s+/g, ' ').trim());
}

test('버전 비중과 표를 그리고, 유효한 버전만 필터 단추가 있어 누르면 그 버전을 넘긴다', async () => {
  const { container, getByText, getAllByRole, onSelectVersion } = mount();
  expect(getByText('버전별 활동 현황')).toBeTruthy();
  const legend = container.querySelector('.ink-stats-vlegend')?.textContent ?? '';
  expect(legend).toContain('1.9.9');
  expect(legend).toContain('75%');
  expect(legend).toContain('25%');

  const rows = [...container.querySelectorAll('table')[0].querySelectorAll('tbody tr')];
  expect(cells(rows[0]).slice(0, 3)).toEqual(['1.9.9', '12', '300분']);
  expect(rows[2].querySelector('button')).toBeNull();

  const buttons = getAllByRole('button', { name: /버전으로 필터$/ });
  expect(buttons.length).toBe(2);
  await fireEvent.click(buttons[1]);
  expect(onSelectVersion).toHaveBeenCalledWith('1.9.8');
});

test('채널·OS·Arch는 이름표로, 모르는 채널·Arch는 미확인으로 보여 준다', () => {
  const { container } = mount();
  const rows = [...container.querySelectorAll('table')[1].querySelectorAll('tbody tr')];
  expect(cells(rows[0])).toEqual(['macOS 앱', 'macOS', 'ARM64 (Apple Silicon / ARM)', '3', '1,500분']);
  expect(cells(rows[1])).toEqual(['Microsoft Store', 'Windows', 'x64 (Intel/AMD)', '9', '250분']);
  expect(cells(rows[2]).slice(0, 3)).toEqual(['미확인', 'unknown', '미확인']);
});

test('버전 전환은 빈 이전 버전을 신규 설치로, 퍼널은 동작별 합계와 최대 대비 폭을 그린다', () => {
  const { container } = mount();
  const upg = [...container.querySelectorAll('table')[2].querySelectorAll('tbody tr')];
  expect(cells(upg[0])).toEqual(['1.9.8 → 1.9.9', '5', '7건']);
  expect(cells(upg[1])).toEqual(['(신규 설치) → 1.9.9', '3', '3건']);

  // popup_shown 70+30=100이 최대, install_launched는 0회라도 보이고 install_failed·release_notes는 숨김
  const funnelEl = container.querySelector('.ink-rel-funnel');
  const funnel = [...(funnelEl?.querySelectorAll('li') ?? [])].map((li) => ({
    text: li.querySelector('.ink-rel-funnel-head')?.textContent?.replace(/\s+/g, ' ').trim(),
    width: /** @type {HTMLElement} */ (li.querySelector('.ink-stats-fill')).style.width,
  }));
  expect(funnel).toEqual([
    { text: '1. 업데이트 알림 표시 100회', width: '100%' },
    { text: '2. 설치 시작 50회', width: '50%' },
    { text: '3. 설치 실행 (install_launched) 0회', width: '0%' },
    { text: '나중에 알림 1회', width: '3%' },
  ]);

  const upd = [...container.querySelectorAll('table')[3].querySelectorAll('tbody tr')];
  expect(cells(upd[0])).toEqual(['1. 업데이트 알림 표시', 'Windows 설치형 (.exe)', '—', '70회']);
  expect(cells(upd[3])).toEqual(['weird_action', '미확인', 'E42', '2회']);

  expect(container.textContent).toContain('75%');
  expect(container.textContent).toContain('전체화면 실행 중');
  expect(container.textContent).toContain('1분 미만');
  expect(container.textContent).toContain('Store 업데이트 감지');
});

test('보조 조회가 실패하면 전환·퍼널 두 칸 모두 안내를 띄우고 그 섹션만 다시 부른다', async () => {
  const data = makeData({
    sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'error', site: 'ok' },
    sectionErrors: { uxAndRelease: { code: 'timeout', message: '시간 초과', retryable: true } },
    versionUpgrades: [],
    updateActions: [],
  });
  const { container, getAllByText, onRetrySection } = mount({ data, retrying: false });
  expect(container.querySelectorAll('.ink-stats-alert').length).toBe(5);
  expect(getAllByText('시간 초과').length).toBe(5);
  expect(container.querySelectorAll('table').length).toBe(2);
  const retry = /** @type {HTMLButtonElement} */ (container.querySelector('.ink-stats-alert button'));
  await fireEvent.click(retry);
  expect(onRetrySection).toHaveBeenCalledWith('uxAndRelease');
});

test('자료가 비면 칸마다 빈 안내를 보여 준다', () => {
  const data = makeData({ versions: [], channels: [], versionUpgrades: [], updateActions: [] });
  const { getByText, container } = mount({ data });
  expect(getByText('버전별 활동 기록이 없습니다.')).toBeTruthy();
  expect(getByText('활동이 관측된 버전이 없습니다.')).toBeTruthy();
  expect(getByText('관측된 채널 데이터가 없습니다.')).toBeTruthy();
  expect(getByText('선택 기간에 버전 전환 기록이 없습니다.')).toBeTruthy();
  expect(getByText('선택 기간에 업데이트 동작 이벤트가 없습니다.')).toBeTruthy();
  expect(container.querySelector('table')).toBeNull();
});

test('영어로 바꾸면 제목·신규 설치·단계 이름이 영어로 나온다', async () => {
  setLang('en');
  const { findByText, getByText, getAllByText } = mount();
  await findByText('Activity by version');
  expect(getByText('(new install)')).toBeTruthy();
  expect(getByText('In-app auto-update funnel')).toBeTruthy();
  // 퍼널 한 줄 + 표 두 줄(채널 두 개)
  expect(getAllByText('1. Update notice shown').length).toBe(3);
});
