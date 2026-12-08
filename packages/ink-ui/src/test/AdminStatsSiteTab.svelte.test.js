// 사용 통계 › 사이트 유입 탭 런타임 시험:
// - 숫자 카드(이전 기간 대비·방문당 페이지·전환율)와 표의 이름표·비중을 원래 계산대로 그린다
// - 그래프 지표를 바꾸면 오늘 값이 그 지표로 바뀐다, 기록 없는 날은 '기록 없음'
// - 사이트 링크는 직접 열지 않고 onOpenLink로 넘긴다
// - 사이트 섹션이 실패하면 안내와 '이 부분만 다시 불러오기'를 보인다
// - 이름표 모듈: 아는 값은 번역, 모르는 값(이름표 없는 호스트 포함)은 그대로
import { fireEvent, render } from '@testing-library/svelte';
import { expect, test, vi } from 'vitest';
import SiteTab from '../lib/components/adminStats/SiteTab.svelte';
import {
  SITE_URL,
  siteDeviceLabel,
  sitePathLabel,
  sitePlacementLabel,
  siteReferrerLabel,
  siteTargetLabel,
} from '../lib/components/adminStats/labels/site.js';
import { locale } from '../lib/i18n/index.svelte.js';

const NO_DAY = { pageviews: null, visits: null, downloadClicks: null, downloadVisits: null };

/** 손으로 만든 최소 사이트 자료 */
function makeSite(over = {}) {
  return {
    pageviews: 120,
    visits: 80,
    downloadClicks: 10,
    downloadVisits: 8,
    prevPageviews: 96,
    prevVisits: 60,
    observedDays: 2,
    firstObservedDay: '2026-12-07',
    daily: [
      { date: '2026-12-06', ...NO_DAY },
      { date: '2026-12-07', pageviews: 70, visits: 50, downloadClicks: 6, downloadVisits: 5 },
      { date: '2026-12-08', pageviews: 50, visits: 30, downloadClicks: 4, downloadVisits: 3 },
    ],
    pages: [
      { key: '/', count: 90, visits: 60 },
      { key: '/guides/mac/', count: 25, visits: 20 },
      { key: '/new-page/', count: 5, visits: 5 },
    ],
    referrers: [
      { key: 'search.naver.com', count: 40, visits: 30 },
      { key: 'news.example.org', count: 3, visits: 3 },
    ],
    devices: [{ key: 'desktop', count: 100, visits: 70 }],
    downloadTargets: [
      { key: 'win-store', count: 7, visits: 6 },
      { key: 'mac-app', count: 3, visits: 2 },
    ],
    downloadPlacements: [{ key: 'hero', count: 10, visits: 8 }],
    campaigns: [{ source: 'blog', medium: '', campaign: 'launch', count: 4, visits: 3 }],
    truncated: false,
    ...over,
  };
}

function makeData(/** @type {any} */ site = makeSite(), status = 'ok', sectionErrors = {}) {
  return /** @type {any} */ ({
    days: 7,
    sections: { hourly: 'ok', workflowDetails: 'ok', uxAndRelease: 'ok', site: status },
    sectionErrors,
    site,
  });
}

/** 표에서 첫 칸 이름표로 행을 찾아 칸 글자를 돌려준다 */
function rowCells(/** @type {HTMLElement} */ container, /** @type {string} */ name) {
  const row = [...container.querySelectorAll('tbody tr')].find((tr) => tr.querySelector('td strong')?.textContent === name);
  return row ? [...row.querySelectorAll('td')].map((td) => (td.textContent ?? '').replace(/\s+/g, ' ').trim()) : null;
}

/** 숫자 카드마다 [제목, 값, 단위, 아랫줄] */
function cardsOf(/** @type {HTMLElement} */ container) {
  return [...container.querySelectorAll('.ink-stats-card')].map((c) => [
    c.querySelector('h3')?.textContent,
    c.querySelector('strong')?.textContent,
    c.querySelector('small')?.textContent ?? '',
    c.querySelector('.ink-stats-foot')?.textContent,
  ]);
}

test('숫자 카드와 표를 원래 계산대로 그린다', () => {
  const { container, getByText } = render(SiteTab, { props: { data: makeData() } });

  expect(cardsOf(container)).toEqual([
    ['페이지 조회', '120', '회', '이전 기간 대비 +25%'],
    ['방문', '80', '회', '방문당 1.5페이지'],
    ['내려받기 클릭', '10', '회', '클릭한 방문 8회'],
    ['방문 → 내려받기 클릭', '10', '%', '내려받기 단추를 한 번 이상 누른 방문 비율'],
  ]);

  expect(getByText("이 기간 첫 수집일: 12월 7일 · 수집 시작 전 날짜는 '기록 없음'으로 둡니다.")).toBeTruthy();

  // 이름표 + 원래 값, 비중은 소수 첫째 자리
  expect(rowCells(container, '홈')).toEqual(['홈 /', '90', '60', '75%']);
  expect(rowCells(container, '사용 안내 · Mac 설치')).toEqual(['사용 안내 · Mac 설치 /guides/mac/', '25', '20', '20.8%']);
  expect(rowCells(container, '/new-page/')).toEqual(['/new-page/', '5', '5', '4.2%']);
  expect(rowCells(container, '네이버 검색')?.[3]).toBe('93%');
  expect(rowCells(container, 'news.example.org')).toEqual(['news.example.org', '3', '3', '7%']);
  expect(rowCells(container, 'Microsoft Store')).toEqual(['Microsoft Store win-store', '7', '6', '70%']);
  expect(rowCells(container, '첫 화면')).toEqual(['첫 화면 hero', '10', '8', '100%']);
  expect(rowCells(container, '데스크톱')).toEqual(['데스크톱 desktop', '100', '70', '100%']);
  expect(rowCells(container, 'blog')).toEqual(['blog', '—', 'launch', '4', '3']);
});

test('이전 기간이 없으면 관측 일수, 방문이 0이면 탭 기준 안내와 —를 보인다', () => {
  const site = makeSite({ prevPageviews: 0, visits: 0, downloadVisits: 0, pageviews: 0, downloadClicks: 0 });
  const { container } = render(SiteTab, { props: { data: makeData(site) } });
  expect(cardsOf(container)).toEqual([
    ['페이지 조회', '—', '', '관측 2일'],
    ['방문', '—', '', '브라우저 탭 기준'],
    ['내려받기 클릭', '—', '', '클릭한 방문 0회'],
    ['방문 → 내려받기 클릭', '—', '', '내려받기 단추를 한 번 이상 누른 방문 비율'],
  ]);
});

test('그래프 지표를 바꾸면 오늘 값이 바뀌고, 기록 없는 날은 기록 없음으로 둔다', async () => {
  const { container, getByRole } = render(SiteTab, { props: { data: makeData() } });
  const summary = () => container.querySelector('.ink-stats-chart-summary strong')?.textContent;
  expect(summary()).toBe('50회');
  await fireEvent.click(getByRole('radio', { name: '방문' }));
  expect(summary()).toBe('30회');
  await fireEvent.click(getByRole('radio', { name: '내려받기 클릭' }));
  expect(summary()).toBe('4회');

  const firstDay = container.querySelector('details tbody tr');
  expect([...(firstDay?.querySelectorAll('td') ?? [])].map((td) => td.textContent?.trim())).toEqual([
    '12월 6일',
    '기록 없음',
    '—',
    '—',
    '—',
  ]);
});

test('사이트·개인정보 링크는 onOpenLink로 넘긴다', async () => {
  const onOpenLink = vi.fn();
  const { getByRole } = render(SiteTab, { props: { data: makeData(), onOpenLink } });
  await fireEvent.click(getByRole('link', { name: 'shookshok.link' }));
  expect(onOpenLink).toHaveBeenLastCalledWith(SITE_URL);
  await fireEvent.click(getByRole('link', { name: /개인정보 처리방침/ }));
  expect(onOpenLink).toHaveBeenLastCalledWith(`${SITE_URL}/privacy/`);
});

test('아직 수집 전이면 그 안내를, 표가 비면 빈 안내를 보인다', () => {
  const site = makeSite({
    firstObservedDay: null,
    observedDays: 0,
    daily: [{ date: '2026-12-08', ...NO_DAY }],
    pages: [],
    referrers: [],
    devices: [],
    downloadTargets: [],
    downloadPlacements: [],
    campaigns: [],
  });
  const { getByText, container } = render(SiteTab, { props: { data: makeData(site) } });
  expect(getByText('이 기간에는 아직 수집된 방문이 없습니다. 사이트 수집이 시작된 뒤부터 쌓입니다.')).toBeTruthy();
  expect(getByText('조회된 페이지가 없습니다.')).toBeTruthy();
  expect(getByText('관측된 유입 경로가 없습니다.')).toBeTruthy();
  expect(getByText('내려받기 클릭이 없습니다.')).toBeTruthy();
  expect(getByText('관측된 기기 정보가 없습니다.')).toBeTruthy();
  expect(getByText('utm 값이 붙은 방문이 없습니다.')).toBeTruthy();
  expect(container.querySelector('.ink-stats-chart-summary strong')?.textContent).toBe('—회');
});

test('사이트 섹션이 실패하면 안내와 다시 불러오기 단추만 보인다', async () => {
  const onRetrySection = vi.fn();
  const failed = render(SiteTab, {
    props: {
      data: makeData(null, 'error', { site: { code: 'TIMEOUT', message: '사이트 조회가 늦어졌어요', retryable: true } }),
      onRetrySection,
    },
  });
  expect(failed.getByText('안내 사이트 유입')).toBeTruthy();
  expect(failed.getByText(SITE_URL)).toBeTruthy();
  expect(failed.getByText('사이트 조회가 늦어졌어요')).toBeTruthy();
  expect(failed.container.querySelector('.ink-stats-card')).toBeNull();
  await fireEvent.click(failed.getByRole('button'));
  expect(onRetrySection).toHaveBeenCalledWith('site');
  failed.unmount();

  // 자료가 있어도 섹션 상태가 error면 실패로 본다
  const stale = render(SiteTab, { props: { data: makeData(makeSite(), 'error'), retrying: true } });
  expect(stale.container.querySelector('.ink-stats-card')).toBeNull();
  expect(/** @type {HTMLButtonElement} */ (stale.getByRole('button')).disabled).toBe(true);
});

test('이름표: 아는 값은 번역, 모르는 값은 그대로(영어 전환 포함)', () => {
  expect(sitePathLabel('/')).toBe('홈');
  expect(sitePathLabel('/guides/screen-zoom/')).toBe('사용 안내 · 화면 확대');
  expect(sitePathLabel('/404')).toBe('없는 주소(404)');
  expect(siteReferrerLabel('m.search.naver.com')).toBe('네이버 검색(모바일)');
  expect(siteReferrerLabel('t.co')).toBe('X(트위터)');
  expect(siteReferrerLabel('example.com')).toBe('example.com');
  expect(siteReferrerLabel('m.example.net')).toBe('m.example.net');
  expect(siteDeviceLabel('tablet')).toBe('태블릿');
  expect(siteTargetLabel('win-portable')).toBe('Windows 휴대용 (.zip)');
  expect(siteTargetLabel('linux')).toBe('linux');
  expect(sitePlacementLabel('faq')).toBe('자주 묻는 질문');

  const prev = locale.lang;
  locale.lang = 'en';
  try {
    expect(sitePathLabel('/guides/mac/')).toBe('Guides · Mac install');
    expect(siteReferrerLabel('direct')).toBe('Direct · bookmark');
    expect(siteTargetLabel('mac-app')).toBe('macOS (.dmg)');
  } finally {
    locale.lang = prev;
  }
});
