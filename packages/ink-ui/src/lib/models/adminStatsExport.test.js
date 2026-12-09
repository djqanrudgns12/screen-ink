import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createFakeClient } from '@screen-ink/client/fake';
import { fetchAdminStats } from './adminStatsFetch.js';
import {
  XLSX_MIME,
  adminStatsFileName,
  adminStatsSheets,
  buildAdminStatsCsv,
  buildAdminStatsJson,
  buildAdminStatsXlsx,
  buildXlsxWorkbook,
  columnName,
  crc32,
  exportAdminStats,
  plainExportLabels,
  sheetNames,
  zipStored,
} from './adminStatsExport.js';

const NOW = () => new Date('2026-12-08T03:00:00Z');
const KO = plainExportLabels('ko');
const EN = plainExportLabels('en');
const enc = new TextEncoder();
const dec = new TextDecoder();

/** 보고서 시트 구성(고유이용자·업데이트관측 포함 11장) */
const ORIGINAL_SHEETS = ['요약', '일별추이', '고유이용자', '시간대별', '12대도구', '세부워크플로', '버전및채널', '업데이트관측', 'UX및설정', '36종커버리지', '사이트유입'];

/** 미리보기용 가짜 조회로 만든 실제 모양의 통계(7일, 운영) */
async function demoData() {
  const client = createFakeClient({ adminStatsDemo: true });
  return fetchAdminStats(client, { days: 7, version: 'all', channel: 'all', os: 'all', arch: 'all', environment: 'production' }, { now: NOW });
}

/**
 * ZIP 풀기(압축 없음만): 끝 레코드 → 중앙 디렉터리 → 각 로컬 헤더.
 * @param {Uint8Array} zip
 */
function readZip(zip) {
  const dv = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  const endAt = zip.length - 22;
  assert.equal(dv.getUint32(endAt, true), 0x06054b50, '끝 레코드 서명');
  const count = dv.getUint16(endAt + 10, true);
  const cdSize = dv.getUint32(endAt + 12, true);
  const cdOffset = dv.getUint32(endAt + 16, true);
  assert.equal(dv.getUint16(endAt + 8, true), count);
  assert.equal(cdOffset + cdSize, endAt, '중앙 디렉터리 바로 뒤가 끝 레코드');
  /** @type {Array<{ name: string, crc: number, data: Uint8Array }>} */
  const entries = [];
  let at = cdOffset;
  for (let i = 0; i < count; i += 1) {
    assert.equal(dv.getUint32(at, true), 0x02014b50, '중앙 디렉터리 서명');
    assert.equal(dv.getUint16(at + 10, true), 0, '압축 없음(STORED)');
    const crc = dv.getUint32(at + 16, true);
    const size = dv.getUint32(at + 20, true);
    assert.equal(dv.getUint32(at + 24, true), size);
    const nameLen = dv.getUint16(at + 28, true);
    const extraLen = dv.getUint16(at + 30, true);
    const commentLen = dv.getUint16(at + 32, true);
    const localAt = dv.getUint32(at + 42, true);
    const name = dec.decode(zip.subarray(at + 46, at + 46 + nameLen));
    assert.equal(dv.getUint32(localAt, true), 0x04034b50, `${name} 로컬 헤더 서명`);
    assert.equal(dv.getUint32(localAt + 14, true), crc, `${name} 로컬·중앙 CRC 일치`);
    const localName = dv.getUint16(localAt + 26, true);
    const localExtra = dv.getUint16(localAt + 28, true);
    const start = localAt + 30 + localName + localExtra;
    entries.push({ name, crc, data: zip.subarray(start, start + size) });
    at += 46 + nameLen + extraLen + commentLen;
  }
  return entries;
}

test('CRC32는 알려진 값과 같다', () => {
  assert.equal(crc32(new Uint8Array()), 0);
  assert.equal(crc32(enc.encode('123456789')), 0xcbf43926);
  assert.equal(crc32(enc.encode('The quick brown fox jumps over the lazy dog')), 0x414fa339);
});

test('열 이름: 0→A, 25→Z, 26→AA, 701→ZZ, 702→AAA', () => {
  assert.deepEqual([0, 25, 26, 701, 702].map(columnName), ['A', 'Z', 'AA', 'ZZ', 'AAA']);
});

test('CSV: BOM + 원본과 같은 첫 줄, 일수만큼 행, CRLF, 따옴표 처리', async () => {
  const data = await demoData();
  const csv = buildAdminStatsCsv(data, KO);
  assert.ok(csv.startsWith('﻿'));
  const lines = csv.slice(1).split('\r\n');
  assert.equal(lines[0], '"날짜(한국 시간)","일일 활성 설치(DAU)","설치 기반(app_alive)","활동 분","사용 세션","앱 실행","앱 오류","기록 상태"');
  assert.equal(lines.length, 1 + data.daily.length);
  assert.equal(data.daily.length, 7);
  assert.ok(!csv.includes('\n\n') && !/[^\r]\n/.test(csv), '줄바꿈은 CRLF만');
  assert.match(lines[1], /^"2026-12-02",/);

  const odd = buildAdminStatsCsv(
    { ...data, daily: [{ date: 'a"b', dau: null, alive: null, minutes: 3, sessions: null, appStarted: 1, errors: 0, events: 0 }] },
    KO,
  );
  assert.equal(odd.slice(1).split('\r\n')[1], '"a""b","","","3","","1","0","기록 없음"');
  assert.match(buildAdminStatsCsv(data, EN).slice(1), /^"Date \(KST\)","Daily active installs \(DAU\)","Installed base \(app_alive\)"/);
});

test('JSON: 화면 자료를 그대로 담고 되읽으면 같다', async () => {
  const data = await demoData();
  const text = buildAdminStatsJson(data);
  assert.deepEqual(JSON.parse(text), data);
  assert.match(text, /^\{\n {2}"days": 7,/);
});

test('파일 이름은 원본 규칙(Shookshok-<종류>-<마지막 날>-<일수>일-<환경>)', async () => {
  const data = await demoData();
  assert.equal(adminStatsFileName(data, 'csv', KO), 'Shookshok-통계-2026-12-08-7일-production.csv');
  assert.equal(adminStatsFileName(data, 'json', KO), 'Shookshok-스냅샷-2026-12-08-7일-production.json');
  assert.equal(adminStatsFileName(data, 'xlsx', KO), 'Shookshok-리포트-2026-12-08-7일-production.xlsx');
  assert.equal(adminStatsFileName(data, 'xlsx', EN), 'Shookshok-report-2026-12-08-7d-production.xlsx');
});

test('시트 구성·첫 줄이 원본과 같고, 기간 시작은 한국 날짜로 적는다', async () => {
  const data = await demoData();
  const sheets = adminStatsSheets(data, KO);
  assert.deepEqual(
    sheets.map((s) => s.name),
    ORIGINAL_SHEETS,
  );
  const byName = Object.fromEntries(sheets.map((s) => [s.name, s.rows]));
  assert.deepEqual(byName['요약'][0], ['항목', '값']);
  assert.deepEqual(byName['요약'][1], ['조회 기간', '2026-12-02 ~ 2026-12-08 (7일, KST)']);
  assert.deepEqual(byName['요약'][3], ['필터(버전/채널/OS/Arch)', 'all / all / all / all']);
  assert.equal(byName['요약'].length, 20);
  assert.deepEqual(byName['일별추이'][0], ['날짜(KST)', 'DAU', '설치 기반', '활동 분', '세션', '앱 실행', '오류', '전체 이벤트']);
  assert.equal(byName['일별추이'].length, 1 + data.daily.length);
  assert.ok(byName['고유이용자'].length > 5);
  assert.ok(byName['업데이트관측'].length > 5);
  assert.deepEqual(byName['시간대별'][0], ['KST 시간대', '활성 설치·일', '활동 분', '세션']);
  assert.equal(byName['시간대별'][1][0], '00시');
  assert.equal(byName['시간대별'].length, 1 + 24);
  assert.deepEqual(byName['12대도구'][0], ['도구 ID', '도구명', '활동 분', '설치·일']);
  assert.equal(byName['12대도구'].length, 1 + data.tools.length);
  assert.deepEqual(byName['세부워크플로'][0], ['영역', '한글 라벨', '원시 키', '횟수', '설치·일']);
  assert.equal(byName['세부워크플로'].length, 1 + data.toolDetails.length);
  assert.deepEqual(byName['버전및채널'][0], ['구분', '채널/버전', 'OS', 'Arch', '활동 분', '설치·일']);
  assert.equal(byName['버전및채널'].length, 1 + data.versions.length + data.channels.length);
  assert.deepEqual(byName['UX및설정'][0], ['분류', '항목', '횟수', '설치·일']);
  assert.equal(byName['UX및설정'].length, 1 + data.uiSurfaces.length + data.settingsActions.length);
  assert.deepEqual(byName['36종커버리지'][0], ['이벤트', '카테고리', '라벨', '수신 여부', '횟수', '설치·일', '최근 수신(UTC)']);
  assert.equal(byName['36종커버리지'].length, 1 + 36);
  assert.deepEqual(byName['사이트유입'][0], ['구분', '항목', '횟수', '방문', '비고']);
  const site = /** @type {NonNullable<typeof data.site>} */ (data.site);
  const siteRows =
    2 + site.daily.length + site.pages.length + site.referrers.length + site.campaigns.length +
    site.devices.length + site.downloadTargets.length + site.downloadPlacements.length;
  assert.equal(byName['사이트유입'].length, 1 + siteRows);

  const failed = adminStatsSheets({ ...data, site: null }, KO).at(-1);
  assert.deepEqual(failed?.rows, [['사이트 유입 섹션 조회에 실패해 이 시트를 채우지 못했습니다.']]);
});

test('XLSX: ZIP 서명으로 시작하고 항목 수·CRC가 맞으며 시트 이름이 원본과 같다', async () => {
  const data = await demoData();
  const bytes = buildAdminStatsXlsx(data, KO);
  assert.ok(bytes instanceof Uint8Array);
  assert.deepEqual([...bytes.subarray(0, 4)], [0x50, 0x4b, 0x03, 0x04]);
  const entries = readZip(bytes);
  assert.equal(entries.length, 5 + ORIGINAL_SHEETS.length);
  assert.deepEqual(entries.slice(0, 5).map((e) => e.name), [
    '[Content_Types].xml',
    '_rels/.rels',
    'xl/workbook.xml',
    'xl/_rels/workbook.xml.rels',
    'xl/styles.xml',
  ]);
  for (const e of entries) assert.equal(crc32(e.data), e.crc, `${e.name} CRC`);

  const text = Object.fromEntries(entries.map((e) => [e.name, dec.decode(e.data)]));
  const names = [...text['xl/workbook.xml'].matchAll(/<sheet name="([^"]*)"/g)].map((m) => m[1]);
  assert.deepEqual(names, ORIGINAL_SHEETS);
  for (let i = 1; i <= ORIGINAL_SHEETS.length; i += 1) {
    assert.ok(text['[Content_Types].xml'].includes(`/xl/worksheets/sheet${i}.xml`));
    assert.ok(text['xl/_rels/workbook.xml.rels'].includes(`Target="worksheets/sheet${i}.xml"`));
  }
  const summary = text['xl/worksheets/sheet1.xml'];
  assert.ok(summary.includes('<c r="A1" t="inlineStr"><is><t xml:space="preserve">항목</t></is></c>'));
  assert.match(summary, /<c r="B5"><v>\d+(\.\d+)?<\/v><\/c>/, '숫자는 숫자 칸');
  assert.equal(XLSX_MIME, 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet');
});

test('XLSX: 글자 이스케이프·제어 문자 제거·빈 칸 생략', () => {
  const zip = buildXlsxWorkbook([{ name: 'a', rows: [['<&>"\'', 'x\u0001y', null, '', 'v_x0041_', 7]] }]);
  const sheet = dec.decode(readZip(zip).find((e) => e.name === 'xl/worksheets/sheet1.xml')?.data);
  assert.ok(sheet.includes('<t xml:space="preserve">&lt;&amp;&gt;&quot;&apos;</t>'));
  assert.ok(sheet.includes('<c r="B1" t="inlineStr"><is><t xml:space="preserve">xy</t></is></c>'));
  assert.ok(!sheet.includes('r="C1"') && !sheet.includes('r="D1"'));
  assert.ok(sheet.includes('v_x005F_x0041_'));
  assert.ok(sheet.includes('<c r="F1"><v>7</v></c>'));
});

test('시트 이름: 31자·금지 문자·앞뒤 작은따옴표·중복·History 처리', () => {
  const long = '가'.repeat(40);
  const out = sheetNames([long, long, 'a/b:c?d*e[f]g\\h', "'quoted'", 'History', '', 'A', 'a']);
  assert.equal(out[0], '가'.repeat(31));
  assert.equal(out[1], `${'가'.repeat(27)} (2)`);
  assert.equal(out[1].length, 31);
  assert.equal(out[2], 'a_b_c_d_e_f_g_h');
  assert.equal(out[3], 'quoted');
  assert.equal(out[4], 'History_');
  assert.equal(out[5], 'Sheet_');
  assert.deepEqual(out.slice(6), ['A', 'a (2)']);
});

test('ZIP: 빈 항목도 담고 중앙 디렉터리 항목 수가 맞다', () => {
  const zip = zipStored([
    { name: 'empty.txt', data: new Uint8Array() },
    { name: 'b.txt', data: enc.encode('123456789') },
  ]);
  const entries = readZip(zip);
  assert.deepEqual(entries.map((e) => [e.name, e.crc, e.data.length]), [
    ['empty.txt', 0, 0],
    ['b.txt', 0xcbf43926, 9],
  ]);
});

test('exportAdminStats: 형식별 파일을 만들어 클라이언트 저장으로 넘기고 결과를 돌려준다', async () => {
  const data = await demoData();
  const client = createFakeClient();
  const saved = await exportAdminStats(client, data, 'xlsx', KO);
  assert.equal(saved.saved, true);
  assert.match(String(saved.path), /Shookshok-리포트-2026-12-08-7일-production\.xlsx$/);
  await exportAdminStats(client, data, 'csv', KO);
  await exportAdminStats(client, data, 'json', KO);
  const reports = client.adminStatsReports;
  assert.deepEqual(reports.map((r) => r.fileName), [
    'Shookshok-리포트-2026-12-08-7일-production.xlsx',
    'Shookshok-통계-2026-12-08-7일-production.csv',
    'Shookshok-스냅샷-2026-12-08-7일-production.json',
  ]);
  assert.equal(reports[0].bytes, buildAdminStatsXlsx(data, KO).length);
  assert.equal(reports[1].bytes, enc.encode(buildAdminStatsCsv(data, KO)).length);

  client.setAdminStats({ saveReport: async () => ({ saved: false }) });
  assert.deepEqual(await exportAdminStats(client, data, 'csv', KO), { saved: false });

  await assert.rejects(exportAdminStats(client, data, /** @type {any} */ ('pdf'), KO), (/** @type {any} */ e) => e.code === 'BAD_FORMAT');
  await assert.rejects(exportAdminStats(/** @type {any} */ ({}), data, 'csv', KO), (/** @type {any} */ e) => e.code === 'UNSUPPORTED');
});

/** 미리보기용 가짜 조회로 만든 전체 기간 통계(운영) */
async function allTimeData(now = NOW) {
  const client = createFakeClient({ adminStatsDemo: true });
  return fetchAdminStats(client, { days: 'all', version: 'all', channel: 'all', os: 'all', arch: 'all', environment: 'production' }, { now });
}

test('전체 기간 내보내기: 파일 이름·조회 기간(2026-12-01 ~ 오늘)·이전 기간 비교 없음', async () => {
  const data = await allTimeData();
  assert.equal(data.days, 'all');
  assert.equal(adminStatsFileName(data, 'csv', KO), 'Shookshok-통계-2026-12-08-전체-production.csv');
  assert.equal(adminStatsFileName(data, 'json', KO), 'Shookshok-스냅샷-2026-12-08-전체-production.json');
  assert.equal(adminStatsFileName(data, 'xlsx', KO), 'Shookshok-리포트-2026-12-08-전체-production.xlsx');
  assert.equal(adminStatsFileName(data, 'xlsx', EN), 'Shookshok-report-2026-12-08-all-production.xlsx');

  const byName = Object.fromEntries(adminStatsSheets(data, KO).map((s) => [s.name, s.rows]));
  assert.deepEqual(byName['요약'][1], ['조회 기간', '2026-12-01 ~ 2026-12-08 (전체 8일, KST)']);
  assert.deepEqual(adminStatsSheets(data, EN)[0].rows[1], ['Period', '2026-12-01 ~ 2026-12-08 (all time, 8 days, KST)']);
  assert.equal(byName['일별추이'].length, 1 + 8);
  assert.equal(byName['일별추이'][1][0], '2026-12-01');
  // 이전 기간이 없으니 'null'이나 0을 적지 않는다
  assert.equal(byName['사이트유입'][1][4], '이전 기간 비교 없음(전체 기간)');
  assert.ok(!JSON.stringify(byName['사이트유입']).includes('null'));
  assert.equal(buildAdminStatsCsv(data, KO).slice(1).split('\r\n').length, 1 + 8);
});

test('92일을 넘는 전체 기간은 주별 시트·CSV로 내보낸다', async () => {
  const data = await allTimeData(() => new Date('2027-06-01T03:00:00Z'));
  assert.equal(data.granularity, 'week');
  assert.equal(adminStatsFileName(data, 'csv', KO), 'Shookshok-통계-2027-06-01-전체-production.csv');
  const sheets = adminStatsSheets(data, KO);
  assert.deepEqual(sheets.map((s) => s.name), ORIGINAL_SHEETS.map((n) => (n === '일별추이' ? '주별추이' : n)));
  const weekly = sheets[1].rows;
  assert.deepEqual(weekly[0], ['주 시작일(KST, 월요일)', '일평균 DAU', '최고 DAU', '활성 설치·일', '설치 기반', '활동 분', '세션', '앱 실행', '오류', '전체 이벤트']);
  assert.equal(weekly.length, 1 + 27);
  assert.equal(weekly[1][0], '2026-11-30');
  assert.deepEqual(sheets[0].rows[1], ['조회 기간', '2026-12-01 ~ 2027-06-01 (전체 183일, KST)']);
  const lines = buildAdminStatsCsv(data, KO).slice(1).split('\r\n');
  assert.equal(lines[0], '"주 시작일(한국 시간, 월요일)","일평균 활성 설치(DAU)","최고 DAU","활성 설치·일","설치 기반(app_alive)","활동 분","사용 세션","앱 실행","앱 오류","기록 상태"');
  assert.equal(lines.length, 1 + 27);
});
