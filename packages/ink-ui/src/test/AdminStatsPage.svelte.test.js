// 관리자 통계 탭 런타임 시험:
// - 키 파일이 없으면 설정창에 탭이 없고, 있으면 '사용 통계' 탭이 생긴다(열어도 사용 통계 기록을 남기지 않음)
// - 조회 결과로 숫자 카드·도구 순위를 그린다
// - 핵심 조회가 실패하면 원인 문구를 보여 준다
// - 탭 6개로 나뉘고, 실패한 보조 항목만 다시 불러온다
import { fireEvent, waitFor, within } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import AdminStatsPage from '../lib/screens/AdminStatsPage.svelte';
import SettingsWindow from '../lib/screens/SettingsWindow.svelte';
import { periodBounds } from '../lib/models/adminStats.js';
import { flushClientState, renderWithClient } from './helpers.js';

const READY = { supported: true, present: true, ready: true, projectId: '1', keyPath: 'C:/x/admin-stats.json' };

/** 조회문 모양으로 어느 항목인지 고른다 */
function sectionOf(/** @type {string} */ sql) {
  if (sql.includes("'act_sum' AS kind")) return 'audience';
  if (sql.includes("'ev_cov' AS kind")) return 'uxAndRelease';
  if (sql.includes("'ver' AS kind")) return 'breakdown';
  if (sql.includes('maxIf(timestamp')) return 'summary';
  if (sql.includes("'sum' AS kind")) return 'site';
  // 일별 상한은 기간 길이라 LIMIT 숫자로는 가를 수 없다(24일이면 시간대와 같아진다) → 열 이름으로 가른다
  if (sql.includes('AS day_key') || sql.includes('AS week_key')) return 'daily';
  if (sql.includes('toHour(')) return 'hourly';
  return 'workflowDetails';
}

function rows() {
  const { through } = periodBounds(7);
  return {
    summary: [[3, 10, 8, 4, 1234, 15, 2, 1, 500, '2026-12-08T02:00:00Z', 20, 5, 9]],
    daily: [[through, 3, 70, 9, 12, 1, 300, 12]],
    breakdown: [
      ['ver', '1.9.9', 100, 6],
      ['tool', 'draw', 60, 4],
    ],
    hourly: [[9, 3, 40, 5]],
    workflowDetails: [],
    uxAndRelease: [['ev_cov', 'active_minute', 120, 10, '2026-12-08 02:00:00']],
    site: [
      ['sum', '', 8, 8, '1,1,0,0'],
      ['day', through, 8, 8, '1,1'],
      ['page', '/', 5, 5, ''],
    ],
    audience: [
      ['act_sum', '', 10, '8,6,2,1,0,0,4,4,4,6,10,8,6,10,8,3,3,5'],
      ['alive_sum', '', 14, '12,9,3,1,0,6,9,9,4'],
      ['ret_gap', 'fresh', 2, ''],
      ['ret_gap', 'consecutive', 4, ''],
      ['dn_ret', '', 0, '1:5:3|2:4:2|3:3:1|7:0:0|14:0:0|30:0:0'],
      ['l7', '3', 4, ''],
      ['l28', '10', 4, ''],
      ['l_meta', '', 4, '4'],
    ],
  };
}

test('키 파일이 없으면 탭이 없고, 있으면 사용 통계 탭이 생기며 열람은 통계에 남지 않는다', async () => {
  const plain = renderWithClient(SettingsWindow, { clientOptions: { platform: 'windows' } });
  await flushClientState();
  expect(plain.queryByRole('button', { name: '사용 통계' })).toBeNull();
  plain.unmount();

  const client = createFakeClient({ platform: 'windows' });
  /** @type {string[]} */
  const sqls = [];
  client.setAdminStats({
    status: READY,
    query: async (sql) => {
      sqls.push(sql);
      return { results: rows()[sectionOf(sql)], is_cached: true, last_refresh: '2026-12-08T02:00:00Z' };
    },
  });
  const { findByRole, getByText } = renderWithClient(SettingsWindow, { client });
  const tab = await findByRole('button', { name: '사용 통계' });
  await fireEvent.click(tab);
  await flushClientState();
  expect(getByText('슉쇽 사용 현황')).toBeTruthy();
  await waitFor(() => expect(sqls.length).toBe(8));

  const preview = await client.getTelemetryPreview();
  expect(preview.items.some((it) => it.properties?.key === 'stats')).toBe(false);
});

test('조회 결과로 숫자 카드와 도구 순위를 그린다', async () => {
  const client = createFakeClient();
  client.setAdminStats({
    status: READY,
    query: async (sql) => ({ results: rows()[sectionOf(sql)], is_cached: false, last_refresh: '2026-12-08T02:00:00Z' }),
  });
  const { findByText, getByText, getAllByText } = renderWithClient(AdminStatsPage, { client, props: { status: READY } });
  await findByText('1,234');
  expect(getByText('화면 판서')).toBeTruthy();
  expect(getByText('스마트 캡처')).toBeTruthy();
  expect(getByText('고유 사용 기기')).toBeTruthy();
  expect(getAllByText('부분(옛 판 20%)').length).toBeGreaterThanOrEqual(1);
  expect(getByText('설치 기반 (app_alive)')).toBeTruthy();
  expect(getByText('D1')).toBeTruthy();
  // 전체 요약은 상위 7개 도구만 보여 준다(관측된 1개 + 미관측 6개)
  expect(getAllByText('미관측').length).toBe(6);
});

test('핵심 조회가 실패하면 원인 문구를 보여 준다', async () => {
  const client = createFakeClient();
  client.setAdminStats({
    status: READY,
    query: async () => {
      throw { code: 'POSTHOG_ACCESS', retryable: false, status: 403 };
    },
  });
  const { findByText } = renderWithClient(AdminStatsPage, { client, props: { status: READY } });
  await findByText('PostHog 키 권한을 확인해 주세요(Query Read 권한과 프로젝트 접근).');
});

test('키 파일이 잘못되면 조회하지 않고 안내만 보여 준다', async () => {
  const client = createFakeClient();
  let calls = 0;
  client.setAdminStats({
    query: async () => {
      calls++;
      return { results: [] };
    },
  });
  const bad = { supported: true, present: true, ready: false, problem: 'KEY_FILE_INVALID', keyPath: 'C:/x/admin-stats.json' };
  const { findByText } = renderWithClient(AdminStatsPage, { client, props: { status: bad } });
  await findByText('키 파일 내용이 올바르지 않아요. projectId(숫자)와 personalApiKey를 확인해 주세요.');
  await flushClientState();
  expect(calls).toBe(0);
});

test('탭 6개로 나뉘고, 사이트 탭에 방문 수가 나오며, 실패한 보조 항목만 다시 불러온다', async () => {
  const client = createFakeClient();
  /** @type {string[]} */
  const sent = [];
  let siteFails = true;
  client.setAdminStats({
    status: READY,
    query: async (sql) => {
      const section = sectionOf(sql);
      sent.push(section);
      if (section === 'site' && siteFails) throw { code: 'TIMEOUT', retryable: true };
      return { results: rows()[section], is_cached: false, last_refresh: '2026-12-08T02:00:00Z' };
    },
  });
  const { findByText, findByRole, getAllByRole } = renderWithClient(AdminStatsPage, { client, props: { status: READY } });
  await findByText('1,234');
  const names = getAllByRole('tab').map((el) => el.textContent?.replace(/s+/g, ' ').trim());
  expect(names.map((n) => n?.split(' ')[0])).toEqual(['전체', '도구', '온보딩·UX·설정', '배포·업데이트·채널', '사이트', '수집·오류·품질']);
  await findByText('일부 보조 섹션을 불러오지 못했습니다 (site).');

  siteFails = false;
  sent.length = 0;
  await fireEvent.click(await findByRole('button', { name: /실패 섹션 재시도/ }));
  await waitFor(() => expect(sent).toEqual(['site']));
  const siteTab = await findByRole('tab', { name: /사이트 유입/ });
  await waitFor(() => expect(siteTab.textContent).toContain('8회'));
  await fireEvent.click(siteTab);
  await flushClientState();
  expect(siteTab.getAttribute('aria-selected')).toBe('true');
});

test('CSV 단추를 누르면 파일 저장을 요청하고 저장 위치를 알려 준다', async () => {
  const client = createFakeClient();
  client.setAdminStats({
    status: READY,
    query: async (sql) => ({ results: rows()[sectionOf(sql)], is_cached: false, last_refresh: '2026-12-08T02:00:00Z' }),
  });
  const { findByText, getByRole } = renderWithClient(AdminStatsPage, { client, props: { status: READY } });
  await findByText('1,234');
  await fireEvent.click(getByRole('button', { name: 'CSV' }));
  await waitFor(() => expect(client.adminStatsReports.length).toBe(1));
  expect(client.adminStatsReports[0].fileName).toMatch(/\.csv$/);
  await findByText(/^저장했습니다:/);
});

test('기간 단추 끝에 전체가 있고, 누르면 이전 기간 없이 전체 기간으로 다시 조회해 비교 줄 없이 그린다', async () => {
  const client = createFakeClient();
  /** @type {string[]} */
  const sqls = [];
  client.setAdminStats({
    status: READY,
    query: async (sql) => {
      sqls.push(sql);
      return { results: rows()[sectionOf(sql)], is_cached: false, last_refresh: '2026-12-08T02:00:00Z' };
    },
  });
  const { findByText, getByRole, container } = renderWithClient(AdminStatsPage, { client, props: { status: READY } });
  await findByText('1,234');
  const group = getByRole('radiogroup', { name: '조회 기간' });
  expect(within(group).getAllByRole('radio').map((el) => el.textContent?.trim())).toEqual(['오늘', '7일', '30일', '90일', '전체']);
  // 7일은 이전 기간과 비교한다
  expect(container.textContent).toContain('이전 기간 일평균 대비');

  sqls.length = 0;
  await fireEvent.click(within(group).getByRole('radio', { name: '전체' }));
  await waitFor(() => expect(sqls.length).toBe(8));
  expect(sqls.some((sql) => sql.includes('INTERVAL'))).toBe(false);
  expect(sqls.some((sql) => sql.includes("toDateTime('2026-11-30 15:00:00', 'UTC')"))).toBe(true);
  await waitFor(() => expect(within(group).getByRole('radio', { name: '전체' }).getAttribute('aria-checked')).toBe('true'));
  await waitFor(() => expect(container.textContent).toContain('12월 1일 ~'));
  expect(container.textContent).not.toContain('이전 기간 일평균 대비');
  expect(container.textContent).toContain('1,234');
});
