import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import net from 'node:net';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const APP_DIR = path.join(REPO_ROOT, 'apps', 'screen-ink');

const WIN_IMAGE_NAMES = new Set(['shookshok.exe', 'screen-ink.exe']);
const POSIX_IMAGE_NAMES = new Set(['shookshok', 'screen-ink']);

const STRIP_ENV_PATTERNS = [
  /^npm_lifecycle_/i,
  /^npm_package_/i,
  /^npm_command$/i,
  /^npm_config_workspace$/i,
  /^npm_config_workspaces$/i,
  /^npm_config_include_workspace_root$/i,
  /^npm_config_local_prefix$/i,
];

function shouldStripEnvKey(key) {
  return STRIP_ENV_PATTERNS.some((pattern) => pattern.test(key));
}

/**
 * Tauri CLI 안내 문구에 들어갈 실행 명령 이름(예: `npm run tauri`)을 구한다.
 * 루트 npm 환경 변수를 정리하기 전에 호출해야 원래 생명주기 이름을 유지할 수 있다.
 */
export function resolveBinName(env = process.env) {
  const lifecycle = env?.npm_lifecycle_event;
  if (!lifecycle) {
    return 'npm run tauri';
  }
  let manager = 'npm';
  if (env.npm_execpath) {
    const stem = path.posix.parse(String(env.npm_execpath).replace(/\\/g, '/')).name.toLowerCase();
    if (stem && stem !== 'npm-cli') {
      manager = stem;
    }
  }
  return `${manager} run ${lifecycle}`;
}

/**
 * 루트 워크스페이스에서 물려받은 npm 생명주기·워크스페이스 변수를 제거해
 * beforeDevCommand/beforeBuildCommand가 apps/screen-ink에서 깨끗하게 실행되도록 만든다.
 */
export function sanitizeNpmEnv(env = process.env, appDir = APP_DIR) {
  const next = {};
  for (const [key, value] of Object.entries(env)) {
    if (shouldStripEnvKey(key) || /^init_cwd$/i.test(key)) {
      continue;
    }
    next[key] = value;
  }
  next.INIT_CWD = appDir;
  return next;
}

function resolveConfigValue(value, originalCwd, appDir, existsSync) {
  if (!value || value.trimStart().startsWith('{') || path.isAbsolute(value)) {
    return value;
  }
  if (existsSync(path.resolve(appDir, value))) {
    return value;
  }
  const fromOriginal = path.resolve(originalCwd, value);
  if (existsSync(fromOriginal)) {
    return fromOriginal;
  }
  return value;
}

/**
 * 루트 기준 상대 `--config` / `-c` 경로를 apps/screen-ink 기준으로 해석될 수 있게 보정한다.
 * `--` 이후 인자는 하위 프로세스 전달용이므로 그대로 둔다.
 */
export function normalizeConfigArgs(args, originalCwd, appDir = APP_DIR, existsSync = fs.existsSync) {
  const out = [];
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === '--') {
      out.push(...args.slice(i));
      break;
    }
    if ((arg === '-c' || arg === '--config') && i + 1 < args.length) {
      out.push(arg, resolveConfigValue(args[i + 1], originalCwd, appDir, existsSync));
      i += 1;
      continue;
    }
    if (arg.startsWith('--config=')) {
      const value = arg.slice('--config='.length);
      out.push(`--config=${resolveConfigValue(value, originalCwd, appDir, existsSync)}`);
      continue;
    }
    if (arg.startsWith('-c=')) {
      const value = arg.slice('-c='.length);
      out.push(`-c=${resolveConfigValue(value, originalCwd, appDir, existsSync)}`);
      continue;
    }
    out.push(arg);
  }
  return out;
}

/**
 * 정리된 환경 변수를 실제 process.env 대상 객체에 제자리 반영한다.
 */
export function applySanitizedEnv(targetEnv, sanitized) {
  for (const key of Object.keys(targetEnv)) {
    if (shouldStripEnvKey(key) || /^init_cwd$/i.test(key)) {
      delete targetEnv[key];
    }
  }
  targetEnv.INIT_CWD = sanitized.INIT_CWD;
}

export function isDevRunArgs(args) {
  return Array.isArray(args) && args[0] === 'dev' && !args.includes('-h') && !args.includes('--help');
}

/**
 * OS별 프로세스 목록 출력에서 실행 중인 슉쇽(Shookshok / screen-ink) 프로세스를 추출한다.
 */
export function parseRunningAppProcesses(stdout, platform = process.platform, currentPid = process.pid) {
  if (!stdout) {
    return [];
  }
  const results = [];
  for (const rawLine of stdout.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) {
      continue;
    }
    if (platform === 'win32') {
      const match = /^"([^"]+)","(\d+)"/.exec(line);
      if (!match) {
        continue;
      }
      const [, name, pidStr] = match;
      const pid = Number(pidStr);
      if (WIN_IMAGE_NAMES.has(name.toLowerCase()) && pid !== currentPid) {
        results.push({ name, pid });
      }
    } else {
      const match = /^(\d+)\s+(.+)$/.exec(line);
      if (!match) {
        continue;
      }
      const [, pidStr, comm] = match;
      const pid = Number(pidStr);
      const base = path.posix.basename(comm.trim());
      if (POSIX_IMAGE_NAMES.has(base.toLowerCase()) && pid !== currentPid) {
        results.push({ name: base, pid });
      }
    }
  }
  return results;
}

/**
 * 실행 중인 슉쇽 프로세스를 조회한다. 조회 도구 실패 시에는 개발 실행을 막지 않도록 빈 배열을 반환한다.
 */
export function findRunningAppProcesses({
  platform = process.platform,
  currentPid = process.pid,
  runExec = execFileSync,
} = {}) {
  try {
    const stdout =
      platform === 'win32'
        ? runExec('tasklist', ['/FO', 'CSV', '/NH'], { encoding: 'utf8', timeout: 3000, windowsHide: true })
        : runExec('ps', ['-eo', 'pid=,comm='], { encoding: 'utf8', timeout: 3000 });
    return parseRunningAppProcesses(stdout, platform, currentPid);
  } catch {
    return [];
  }
}

export function formatRunningAppMessage(processes, platform = process.platform) {
  const summary = processes.map((p) => `${p.name} (PID ${p.pid})`).join(', ');
  const killStep =
    platform === 'win32'
      ? `  2. 강제 종료 명령: Stop-Process -Id ${processes.map((p) => p.pid).join(', ')} -Force\n     (강제 종료 후 트레이에 아이콘이 남아 보이면 마우스를 올리면 사라집니다)`
      : `  2. 강제 종료 명령: kill ${processes.map((p) => p.pid).join(' ')}`;

  return [
    `[tauri] 이미 실행 중인 슉쇽 프로세스가 감지되었습니다: ${summary}`,
    '중복 실행 방지(single-instance) 때문에 기존 슉쇽이 켜져 있으면 `npm run tauri dev` 개발 앱이 켜지자마자 종료되어 Vite `code 4294967295` 오류가 납니다.',
    '해결 방법:',
    '  1. 시스템 트레이의 기존 슉쇽 아이콘 → [끝내기]로 종료하세요.',
    killStep,
    '  3. 종료 후 다시 `npm run tauri dev`를 실행하세요. (검사를 건너뛰려면 SCREEN_INK_SKIP_INSTANCE_CHECK=1)',
  ].join('\n');
}

/**
 * `--features store-build`가 포함되고 `CARGO_TARGET_DIR`가 비어 있으면
 * `target-store`로 격리 경로를 반환한다.
 */
export function resolveStoreTargetDir(args, env = process.env, repoRoot = REPO_ROOT) {
  if (String(env?.CARGO_TARGET_DIR ?? '').trim() !== '') {
    return null;
  }
  const list = Array.isArray(args) ? args : [];
  for (let i = 0; i < list.length; i += 1) {
    const arg = list[i];
    if (arg === '--') {
      break;
    }
    let val = '';
    if ((arg === '--features' || arg === '-f') && i + 1 < list.length) {
      val = String(list[++i] ?? '');
    } else if (arg.startsWith('--features=')) {
      val = arg.slice('--features='.length);
    } else if (arg.startsWith('-f=')) {
      val = arg.slice('-f='.length);
    }
    if (val) {
      const tokens = val.split(/[,\s]+/).map((s) => s.trim()).filter(Boolean);
      if (tokens.includes('store-build')) {
        return path.join(repoRoot, 'target-store');
      }
    }
  }
  return null;
}

export const DEV_PORT_DEFAULT = 1420;

/** `vite.config.js`의 `port:` 값을 읽는다(없으면 1420). 개발 서버는 `strictPort`라 이 포트가 비어 있어야 한다. */
export function readDevPort(viteConfigText) {
  const m = /\bport:\s*(\d{2,5})\b/.exec(String(viteConfigText ?? ''));
  return m ? Number(m[1]) : DEV_PORT_DEFAULT;
}

/** `host:port`에서 누가 듣고 있으면 true, 연결 거절·오류·시간 초과면 false. */
export function probePort(port, host, timeoutMs = 300, connect = net.connect) {
  return new Promise((resolve) => {
    let done = false;
    let sock = null;
    const finish = (value) => {
      if (done) return;
      done = true;
      try {
        sock?.destroy();
      } catch {
        /* 이미 닫힘 */
      }
      resolve(value);
    };
    sock = connect({ port, host });
    sock.once('connect', () => finish(true));
    sock.once('error', () => finish(false));
    sock.setTimeout(timeoutMs, () => finish(false));
  });
}

/** `localhost`는 IPv4·IPv6 어느 쪽으로도 풀릴 수 있어 둘 다 본다. */
export async function isPortBusy(port, probe = probePort) {
  const results = await Promise.all([probe(port, '127.0.0.1'), probe(port, '::1')]);
  return results.some(Boolean);
}

export function formatPortBusyMessage(port, platform = process.platform) {
  const how =
    platform === 'win32'
      ? `  PowerShell: Get-NetTCPConnection -LocalPort ${port} -State Listen | Select-Object OwningProcess  →  Stop-Process -Id <번호>`
      : `  lsof -nP -iTCP:${port} -sTCP:LISTEN  →  kill <PID>`;
  return [
    `개발 서버 포트 ${port}를 이미 다른 프로세스가 쓰고 있어요(앞서 띄운 개발 서버가 남아 있을 가능성이 커요).`,
    '그 프로세스를 끈 뒤 다시 실행하세요:',
    how,
    '이 확인을 건너뛰려면 SCREEN_INK_SKIP_PORT_CHECK=1',
  ].join('\n');
}

export async function runTauri(rawArgs = process.argv.slice(2)) {
  const originalCwd = process.cwd();
  const binName = resolveBinName(process.env);
  const args = normalizeConfigArgs(rawArgs, originalCwd, APP_DIR);

  if (isDevRunArgs(args) && process.env.SCREEN_INK_SKIP_INSTANCE_CHECK !== '1') {
    const running = findRunningAppProcesses();
    if (running.length > 0) {
      console.error(formatRunningAppMessage(running));
      process.exit(1);
    }
  }

  if (isDevRunArgs(args) && process.env.SCREEN_INK_SKIP_PORT_CHECK !== '1') {
    let port = DEV_PORT_DEFAULT;
    try {
      port = readDevPort(fs.readFileSync(path.join(APP_DIR, 'vite.config.js'), 'utf8'));
    } catch {
      /* 설정을 못 읽으면 기본 포트로 본다 */
    }
    if (await isPortBusy(port)) {
      console.error(formatPortBusyMessage(port));
      process.exit(1);
    }
  }

  const req = createRequire(path.join(APP_DIR, 'package.json'));
  let cli;
  try {
    cli = req('@tauri-apps/cli/main');
  } catch (err) {
    if (err?.code === 'MODULE_NOT_FOUND') {
      console.error('@tauri-apps/cli를 찾을 수 없습니다. 저장소 루트에서 "npm ci"를 먼저 실행해 주세요(다른 OS에서 설치한 node_modules면 지우고 다시).');
      process.exit(1);
    }
    throw err;
  }

  applySanitizedEnv(process.env, sanitizeNpmEnv(process.env, APP_DIR));
  const isolatedTargetDir = resolveStoreTargetDir(args, process.env, REPO_ROOT);
  if (isolatedTargetDir) {
    process.env.CARGO_TARGET_DIR = isolatedTargetDir;
  }
  process.chdir(APP_DIR);

  try {
    await cli.run(args, binName);
  } catch (err) {
    if (typeof cli.logError === 'function') {
      cli.logError(err?.message ?? String(err));
    } else {
      console.error(err);
    }
    process.exit(1);
  }
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  void runTauri();
}
