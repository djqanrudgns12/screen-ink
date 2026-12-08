// 관리자 통계 탭 런타임 시험:
// - 키 파일이 없으면 설정창에 탭이 없고, 있으면 '사용 통계' 탭이 생긴다(열어도 사용 통계 기록을 남기지 않음)
// - 조회 결과로 숫자 카드·도구 순위를 그린다
// - 핵심 조회가 실패하면 원인 문구를 보여 준다
import { fireEvent, waitFor } from '@testing-library/svelte';
import { expect, test } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import AdminStatsPage from '../lib/screens/AdminStatsPage.svelte';
import SettingsWindow from '../lib/screens/SettingsWindow.svelte';
import { periodBounds } from '../lib/models/adminStats.js';
import { flushClientState, renderWithClient } from './helpers.js';

const READY = { supported: true, present: true, ready: true, projectId: '1', keyPath: 'C:/x/admin-stats.json' };

/** 조회문 모양으로 어느 항목인지 고른다 */
function sectionOf(/** @type {string} */ sql) {
  if (sql.includes("'ev_cov' AS kind")) return 'uxAndRelease';
  if (sql.includes("'ver' AS kind")) return 'breakdown';
  if (sql.includes('maxIf(timestamp')) return 'summary';
  if (sql.includes('LIMIT 24')) return 'hourly';
  if (sql.includes('LIMIT 90')) return 'daily';
  return 'workflowDetails';
}

function rows() {
  const { through } = periodBounds(7);
  return {
    summary: [[3, 10, 8, 4, 1234, 15, 2, 1, 500, '2026-12-08T02:00:00Z', 20, 5, 9]],
    daily: [[through, 3, 70, 9, 12, 1, 300]],
    breakdown: [
      ['ver', '1.9.9', 100, 6],
      ['tool', 'draw', 60, 4],
    ],
    hourly: [[9, 3, 40, 5]],
    workflowDetails: [],
    uxAndRelease: [['ev_cov', 'active_minute', 120, 10, '2026-12-08 02:00:00']],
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
  await waitFor(() => expect(sqls.length).toBe(6));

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
  expect(getByText('설정·도움말·업데이트')).toBeTruthy();
  expect(getAllByText('미관측').length).toBe(11);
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
