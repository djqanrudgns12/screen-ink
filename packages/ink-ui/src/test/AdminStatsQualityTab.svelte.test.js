// 사용 통계 › 수집·오류·품질 탭 런타임 시험:
// - 섹션별 상태·조회 시간을 그리고, 실패·캐시 섹션에만 재시도 단추를 둔다
// - app_error와 업데이트 실패 코드를 한 표로 합친다(오류 코드 없는 업데이트는 뺀다)
// - 대시보드 단추는 프로젝트 번호로 주소를 만들어 onOpenLink로 넘기고, 번호가 없으면 막힌다
// - 36종 커버리지는 이름표·분류·수신 여부로 거르고, 섹션 실패 때는 다시 불러오기 안내를 보인다
import { fireEvent, render } from '@testing-library/svelte';
import { expect, test, vi } from 'vitest';
import QualityTab from '../lib/components/adminStats/QualityTab.svelte';
import { EVENT_SPECS } from '../lib/models/adminStats.js';
import { eventCategoryLabel, eventLabel } from '../lib/components/adminStats/labels/events.js';
import { locale } from '../lib/i18n/index.svelte.js';

/** 손으로 만든 최소 자료(탭이 읽는 필드만) */
function makeData(over = {}) {
  return /** @type {any} */ ({
    days: 7,
    environment: 'production',
    calculatedAt: '2026-12-08T02:00:00Z',
    queriedAt: '2026-12-08T02:05:00Z',
    summary: { events: 500, lastEvent: '2026-12-08T01:30:00Z' },
    sections: { hourly: 'ok', workflowDetails: 'stale', uxAndRelease: 'ok', site: 'error', audience: 'ok' },
    queryTimings: { summary: 321, hourly: 45 },
    sectionErrors: {},
    errors: [{ code: 'capture:save_failed', count: 4, installDays: 2 }],
    updateActions: [
      { action: 'install_failed', updateChannel: 'win-nsis', errorCode: 'sig', count: 3, installDays: 1 },
      { action: 'popup_shown', updateChannel: 'win-nsis', errorCode: '', count: 9, installDays: 5 },
    ],
    eventCoverage: [
      { event: 'capture_completed', category: 'capture', toolId: 'capture_region', count: 1234, installDays: 6, lastSeenAt: '2026-12-08T01:00:00Z', observed: true },
      { event: 'live_zoom_finished', category: 'live_zoom', toolId: 'live_zoom', count: 0, installDays: 0, lastSeenAt: null, observed: false },
      { event: 'app_error', category: 'quality', toolId: null, count: 2, installDays: 1, lastSeenAt: null, observed: true },
    ],
    ...over,
  });
}

test('섹션 상태와 조회 시간을 그리고, 정상이 아닌 섹션만 재시도한다', async () => {
  const onRetrySection = vi.fn();
  const { getByText, getAllByRole, container } = render(QualityTab, {
    props: { data: makeData(), missingDays: 2, projectId: '42', onRetrySection },
  });
  expect(getByText('PostHog 프로젝트 42 · 부분 격리 실행')).toBeTruthy();
  expect(getByText('운영 (production)')).toBeTruthy();
  expect(getByText('2 / 7일')).toBeTruthy();
  expect(getByText('슉쇽 전용 키 사용 중')).toBeTruthy();

  const rows = [...container.querySelectorAll('.ink-quality-section')];
  expect(rows.map((r) => r.getAttribute('data-status'))).toEqual(['ok', 'ok', 'stale', 'ok', 'error', 'ok']);
  expect(rows[0].textContent).toContain('상태: 정상 · 321ms');
  expect(rows[1].textContent).toContain('상태: 정상 · 45ms');
  expect(rows[2].textContent).toContain('이전 정상 캐시 표시');
  expect(rows[4].textContent).toContain('조회 실패');

  const retry = getAllByRole('button', { name: '재시도' });
  expect(retry.length).toBe(2);
  await fireEvent.click(retry[1]);
  expect(onRetrySection).toHaveBeenCalledWith('site');
});

test('조회 중에는 재시도 단추가 막히고, 공용 키 폴백이면 그렇게 알린다', () => {
  const { getAllByRole, getByText } = render(QualityTab, {
    props: { data: makeData({ usingFallbackKey: true }), missingDays: 0, projectId: '42', retrying: true },
  });
  expect(getByText('공용 키 폴백 중 (전용 키 등록 권장)')).toBeTruthy();
  for (const b of getAllByRole('button', { name: '재시도' })) expect(/** @type {HTMLButtonElement} */ (b).disabled).toBe(true);
});

test('app_error와 업데이트 실패 코드를 한 표로 합친다', () => {
  const { container } = render(QualityTab, { props: { data: makeData(), missingDays: 0, projectId: '42' } });
  const cells = [...container.querySelectorAll('tbody tr')].map((tr) =>
    [...tr.querySelectorAll('td')].map((td) => td.textContent?.replace(/\s+/g, ' ').trim()),
  );
  expect(cells).toEqual([
    ['capture:save_failed app_error', '2', '4회'],
    ['update:sig update_action', '1', '3회'],
  ]);
});

test('오류가 없으면 관측 여부에 따라 다른 안내를 보인다', () => {
  const quiet = render(QualityTab, {
    props: { data: makeData({ errors: [], updateActions: [] }), missingDays: 0, projectId: '42' },
  });
  expect(quiet.getByText('선택 기간에 수집된 오류가 없습니다.')).toBeTruthy();
  quiet.unmount();

  const none = render(QualityTab, {
    props: { data: makeData({ errors: [], updateActions: [], summary: { events: 0, lastEvent: null } }), missingDays: 7, projectId: '42' },
  });
  expect(none.getByText('관측 데이터가 없습니다.')).toBeTruthy();
});

test('대시보드 단추는 프로젝트 번호로 주소를 만들어 넘기고, 번호가 없으면 막힌다', async () => {
  const onOpenLink = vi.fn();
  const withId = render(QualityTab, { props: { data: makeData(), missingDays: 0, projectId: '42', onOpenLink } });
  await fireEvent.click(withId.getByRole('button', { name: /일일 운영 현황 \(KST\)/ }));
  expect(onOpenLink).toHaveBeenCalledWith('https://us.posthog.com/project/42/dashboard/2442582');
  expect(withId.getByText('다른 프로젝트와 독립된 Project 42 (Asia/Seoul)')).toBeTruthy();
  withId.unmount();

  onOpenLink.mockClear();
  const noId = render(QualityTab, { props: { data: makeData(), missingDays: 0, projectId: null, onOpenLink } });
  const btn = /** @type {HTMLButtonElement} */ (noId.getByRole('button', { name: /배포 · 업데이트 · 안정성/ }));
  expect(btn.disabled).toBe(true);
  await fireEvent.click(btn);
  expect(onOpenLink).not.toHaveBeenCalled();
  expect(noId.getByText('프로젝트 번호를 알 수 없어 대시보드를 열 수 없습니다.')).toBeTruthy();
});

test('커버리지 카드는 이름표·분류·건수를 보이고 수신 여부로 거른다', async () => {
  const { container, getByText, getByRole } = render(QualityTab, {
    props: { data: makeData(), missingDays: 0, projectId: '42' },
  });
  expect(getByText('36종 이벤트 수신 커버리지')).toBeTruthy();
  expect(getByText('표준 스키마 36종 중 2종 수신됨 (선택 기간·필터 기준)')).toBeTruthy();
  const names = () => [...container.querySelectorAll('.ink-quality-cov-name')].map((n) => n.textContent);
  expect(names()).toEqual(['스마트 캡처 완료', '실시간 확대 종료', '앱 복구 오류']);
  const first = /** @type {HTMLElement} */ (container.querySelector('.ink-quality-cov-card'));
  expect(first.textContent).toContain('1,234건');
  expect(first.textContent).toContain('캡처 · 주석 · 결과 카드 · ');

  await fireEvent.click(getByRole('radio', { name: /미수신/ }));
  expect(names()).toEqual(['실시간 확대 종료']);
  await fireEvent.click(getByRole('radio', { name: /^수신/ }));
  expect(names()).toEqual(['스마트 캡처 완료', '앱 복구 오류']);
});

test('커버리지 섹션이 실패하면 카드 대신 그 섹션만 다시 불러오는 안내를 보인다', async () => {
  const onRetrySection = vi.fn();
  const { container } = render(QualityTab, {
    props: {
      data: makeData({
        sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'error', site: 'ok' },
        sectionErrors: { uxAndRelease: { code: 'timeout', message: '집계 시간이 너무 길어요', retryable: true } },
      }),
      missingDays: 0,
      projectId: '42',
      onRetrySection,
    },
  });
  expect(container.querySelector('.ink-quality-cov')).toBeNull();
  const alert = /** @type {HTMLElement} */ (container.querySelector('.ink-stats-alert'));
  expect(alert.textContent).toContain('집계 시간이 너무 길어요');
  await fireEvent.click(/** @type {HTMLElement} */ (alert.querySelector('button')));
  expect(onRetrySection).toHaveBeenCalledWith('uxAndRelease');
});

test('36종 이벤트와 11개 분류에 모두 이름표가 있다(영어 포함)', () => {
  for (const spec of EVENT_SPECS) {
    expect(eventLabel(spec.name), spec.name).not.toBe(spec.name);
    expect(eventCategoryLabel(spec.category), spec.category).not.toBe(spec.category);
  }
  const prev = locale.lang;
  try {
    locale.lang = 'en';
    expect(eventLabel('capture_completed')).toBe('Smart capture completed');
    expect(eventCategoryLabel('system_ui')).toBe('Onboarding · settings · updates');
  } finally {
    locale.lang = prev;
  }
  expect(eventLabel('brand_new_event')).toBe('brand_new_event');
});
