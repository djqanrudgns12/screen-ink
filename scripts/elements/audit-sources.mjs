// Phase 0 원천 라이선스·커밋 SHA 잠금 감사기.
// 사용: node scripts/elements/audit-sources.mjs
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const LOCK_PATH = path.join(ROOT, 'scripts/elements/sources.lock.json');

export function validateSourcesLock(lock) {
  const errors = [];
  if (!lock || typeof lock !== 'object') {
    return ['sources.lock.json이 올바른 JSON 객체가 아닙니다.'];
  }
  const allowed = new Set(lock.allowedSpdx || []);
  const forbidden = new Set(lock.forbiddenSpdx || []);
  const rejectedIds = new Set((lock.rejected || []).map((r) => r.id));
  const seenIds = new Set();

  if (!lock.fluent3dBenchmark?.selected) {
    errors.push('fluent3dBenchmark.selected가 확정되지 않았습니다.');
  }

  for (const src of lock.approved || []) {
    if (!src.id) {
      errors.push('approved 항목에 id가 누락되었습니다.');
      continue;
    }
    if (seenIds.has(src.id)) errors.push(`중복된 approved id: ${src.id}`);
    seenIds.add(src.id);
    if (rejectedIds.has(src.id)) errors.push(`거부 목록과 중복된 id: ${src.id}`);

    if (!src.spdx || !allowed.has(src.spdx) || forbidden.has(src.spdx)) {
      errors.push(`허용되지 않은 SPDX(${src.spdx}): ${src.id}`);
    }
    if (!src.author || !String(src.author).trim()) {
      errors.push(`원작자(author) 누락: ${src.id}`);
    }
    if (!src.commitSha && !src.npmIntegrity) {
      errors.push(`커밋 SHA 또는 npm 무결성 해시 누락: ${src.id}`);
    }
    if (!src.sourceUrl || !/^https:\/\//.test(src.sourceUrl)) {
      errors.push(`공식 출처 URL 누락: ${src.id}`);
    }
    if ((src.spdx === 'CC-BY-4.0' || src.spdx === 'CC-BY-3.0') && !src.requiresUserAttribution) {
      errors.push(`CC-BY 항목은 requiresUserAttribution=true 여야 합니다: ${src.id}`);
    }
    if ((src.spdx === 'CC-BY-4.0' || src.spdx === 'CC-BY-3.0') && (!src.modifiedNote || !src.modifiedNote.trim())) {
      errors.push(`CC-BY 항목은 변형 내역(modifiedNote)이 필수입니다: ${src.id}`);
    }
    if (String(src.name + ' ' + src.modifiedNote).includes('원문 확인 필요')) {
      errors.push(`미확인 태그 잔존: ${src.id}`);
    }
  }

  for (const d of lock.searchDictionaries || []) {
    if (!d.id) errors.push('searchDictionaries 항목에 id가 누락되었습니다.');
    if (!d.spdx || !allowed.has(d.spdx) || forbidden.has(d.spdx)) {
      errors.push(`허용되지 않은 사전 SPDX(${d.spdx}): ${d.id}`);
    }
    if (!d.author || !String(d.author).trim()) {
      errors.push(`사전 원작자(author) 누락: ${d.id}`);
    }
    if (!d.sourceUrl || !/^https:\/\//.test(d.sourceUrl)) {
      errors.push(`사전 공식 출처 URL 누락: ${d.id}`);
    }
    if (!d.npmVersion || !d.npmIntegrity) {
      errors.push(`사전 npm 버전 또는 무결성 해시 누락: ${d.id}`);
    }
  }

  if (!Array.isArray(lock.approved) || lock.approved.length < 15) {
    errors.push('approved 팩 목록이 비정상적으로 적습니다.');
  }
  return errors;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  const lock = JSON.parse(fs.readFileSync(LOCK_PATH, 'utf8'));
  const errs = validateSourcesLock(lock);
  if (errs.length) {
    console.error('sources.lock 감사 실패:\n' + errs.map((e) => `  - ${e}`).join('\n'));
    process.exit(1);
  }
  const tier2Count = lock.approved.filter((s) => s.requiresUserAttribution).length;
  console.log(
    `sources.lock OK: approved=${lock.approved.length} (Tier1=${lock.approved.length - tier2Count}, Tier2/CC-BY=${tier2Count}), rejected=${lock.rejected.length}, fluent3d=${lock.fluent3dBenchmark.selected}`,
  );
}
