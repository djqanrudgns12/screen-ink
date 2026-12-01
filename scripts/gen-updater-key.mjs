/**
 * 슉쇽(ShookShok) 전용 minisign 업데이터 키쌍(K1 현재 · K2 예비)을 생성하거나 기존 공개키를 읽는다.
 * - 개인키 파일은 저장소 밖에만 기록하고, stdout에는 오직 공개키(base64)와 keyId만 출력한다.
 * - 기본 저장 경로: ~/.tauri (`SHOOKSHOK_KEY_BACKUP_DIR` 지정 시 추가 오프라인 백업 동기화)
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { decodePublicKey, generateKeyPair } from './lib/minisign.mjs';

const primaryDir = process.env.SHOOKSHOK_KEY_DIR || path.join(homedir(), '.tauri');
const backupDir = process.env.SHOOKSHOK_KEY_BACKUP_DIR || null;

const slots = [
  { id: 'k1', file: 'shookshok-updater-k1', comment: 'shookshok-updater-k1 (current)' },
  { id: 'k2', file: 'shookshok-updater-k2', comment: 'shookshok-updater-k2 (backup-next)' },
];

for (const dir of [primaryDir, ...(backupDir ? [backupDir] : [])]) {
  mkdirSync(dir, { recursive: true });
}

for (const slot of slots) {
  const skPrimary = path.join(primaryDir, `${slot.file}.key`);
  const pkPrimary = path.join(primaryDir, `${slot.file}.key.pub`);
  const skBackup = backupDir ? path.join(backupDir, `${slot.file}.key`) : null;
  const pkBackup = backupDir ? path.join(backupDir, `${slot.file}.key.pub`) : null;

  let publicKeyText;
  if (existsSync(skPrimary) && existsSync(pkPrimary)) {
    publicKeyText = readFileSync(pkPrimary, 'utf8');
    if (skBackup && !existsSync(skBackup)) writeFileSync(skBackup, readFileSync(skPrimary, 'utf8'), { mode: 0o600 });
    if (pkBackup && !existsSync(pkBackup)) writeFileSync(pkBackup, publicKeyText);
  } else if (skBackup && pkBackup && existsSync(skBackup) && existsSync(pkBackup)) {
    publicKeyText = readFileSync(pkBackup, 'utf8');
    writeFileSync(skPrimary, readFileSync(skBackup, 'utf8'), { mode: 0o600 });
    writeFileSync(pkPrimary, publicKeyText);
  } else {
    const generated = generateKeyPair(slot.comment);
    const skJson = `${JSON.stringify(generated.secretPayload, null, 2)}\n`;
    publicKeyText = generated.publicKeyText;
    writeFileSync(skPrimary, skJson, { mode: 0o600 });
    writeFileSync(pkPrimary, publicKeyText);
    if (skBackup && pkBackup) {
      writeFileSync(skBackup, skJson, { mode: 0o600 });
      writeFileSync(pkBackup, publicKeyText);
    }
  }

  const parsed = decodePublicKey(publicKeyText);
  console.log(`${slot.id.toUpperCase()} keyId=${parsed.keyId} pubkey=${parsed.publicKeyBase64}`);
}
