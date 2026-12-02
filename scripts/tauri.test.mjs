import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import fs from 'node:fs';
import net from 'node:net';
import {
  APP_DIR,
  DEV_PORT_DEFAULT,
  REPO_ROOT,
  formatPortBusyMessage,
  isPortBusy,
  probePort,
  readDevPort,
  findRunningAppProcesses,
  formatRunningAppMessage,
  isDevRunArgs,
  normalizeConfigArgs,
  parseRunningAppProcesses,
  resolveBinName,
  resolveStoreTargetDir,
  sanitizeNpmEnv,
} from './tauri.mjs';

test('sanitizeNpmEnv는 루트 npm 생명주기/워크스페이스 변수를 지우고 빌드 환경은 보존한다', () => {
  const input = {
    PATH: 'C:\\Windows\\System32',
    CARGO_TARGET_DIR: 'D:\\dev-cache\\screen-ink\\target',
    SCREEN_INK_LOG: 'debug',
    INIT_CWD: REPO_ROOT,
    npm_lifecycle_event: 'tauri',
    npm_lifecycle_script: 'node scripts/tauri.mjs',
    npm_package_name: 'screen-ink-workspace',
    npm_command: 'run-script',
    npm_config_workspace: '@screen-ink/app',
    npm_config_workspaces: 'true',
    npm_config_include_workspace_root: 'true',
    npm_config_local_prefix: REPO_ROOT,
  };

  const out = sanitizeNpmEnv(input, APP_DIR);

  assert.equal(out.PATH, input.PATH);
  assert.equal(out.CARGO_TARGET_DIR, input.CARGO_TARGET_DIR);
  assert.equal(out.SCREEN_INK_LOG, 'debug');
  assert.equal(out.INIT_CWD, APP_DIR);

  for (const stripped of [
    'npm_lifecycle_event',
    'npm_lifecycle_script',
    'npm_package_name',
    'npm_command',
    'npm_config_workspace',
    'npm_config_workspaces',
    'npm_config_include_workspace_root',
    'npm_config_local_prefix',
  ]) {
    assert.equal(Object.hasOwn(out, stripped), false, `${stripped}는 제거되어야 한다`);
  }
});

test('resolveBinName은 npm/pnpm 생명주기를 반영하고 미설정 시 기본값을 돌려준다', () => {
  assert.equal(
    resolveBinName({
      npm_lifecycle_event: 'tauri',
      npm_execpath: 'C:\\Program Files\\nodejs\\node_modules\\npm\\bin\\npm-cli.js',
    }),
    'npm run tauri',
  );
  assert.equal(
    resolveBinName({
      npm_lifecycle_event: 'app:dev',
      npm_execpath: '/usr/local/lib/node_modules/pnpm/bin/pnpm.cjs',
    }),
    'pnpm run app:dev',
  );
  assert.equal(resolveBinName({}), 'npm run tauri');
});

test('normalizeConfigArgs는 앱 기준 경로·인라인 JSON·-- 이후 인자는 유지하고 루트 상대 경로만 보정한다', () => {
  const originalCwd = REPO_ROOT;
  const appRelative = 'src-tauri/tauri.macos.conf.json';
  const rootRelative = 'custom.json';
  const existing = new Set([
    path.resolve(APP_DIR, appRelative),
    path.resolve(originalCwd, rootRelative),
  ]);
  const fakeExists = (p) => existing.has(path.resolve(p));

  assert.deepEqual(
    normalizeConfigArgs(['dev', '-c', rootRelative, `--config=${rootRelative}`], originalCwd, APP_DIR, fakeExists),
    [
      'dev',
      '-c',
      path.resolve(originalCwd, rootRelative),
      `--config=${path.resolve(originalCwd, rootRelative)}`,
    ],
  );

  assert.deepEqual(
    normalizeConfigArgs(['build', '--config', appRelative], originalCwd, APP_DIR, fakeExists),
    ['build', '--config', appRelative],
  );

  const inlineJson = '{"build":{"devUrl":"http://localhost:1421"}}';
  assert.deepEqual(
    normalizeConfigArgs(['dev', '--config', inlineJson], originalCwd, APP_DIR, fakeExists),
    ['dev', '--config', inlineJson],
  );

  assert.deepEqual(
    normalizeConfigArgs(['dev', '--', '--config', rootRelative], originalCwd, APP_DIR, fakeExists),
    ['dev', '--', '--config', rootRelative],
  );
});

test('실제 scripts/tauri.mjs --version 스모크 실행이 tauri-cli 버전을 출력한다', () => {
  // 실패하면 자식의 종료 코드·신호·표준 오류를 그대로 실패 문구에 싣는다(CI에서 간헐 실패 원인이 기록에 남도록).
  const res = spawnSync(process.execPath, [path.join(REPO_ROOT, 'scripts', 'tauri.mjs'), '--version'], {
    encoding: 'utf8',
  });
  const detail = `status=${res.status} signal=${res.signal} error=${res.error?.message ?? ''}\nstderr:\n${res.stderr}\nstdout:\n${res.stdout}`;
  assert.equal(res.status, 0, detail);
  assert.match(res.stdout.trim(), /^tauri-cli\s+\d+\.\d+\.\d+/, detail);
});

test('isDevRunArgs는 도움말이 아닌 dev 실행만 참으로 판정한다', () => {
  assert.equal(isDevRunArgs(['dev']), true);
  assert.equal(isDevRunArgs(['dev', '--no-watch']), true);
  assert.equal(isDevRunArgs(['dev', '--help']), false);
  assert.equal(isDevRunArgs(['dev', '-h']), false);
  assert.equal(isDevRunArgs(['build']), false);
  assert.equal(isDevRunArgs(['--version']), false);
  assert.equal(isDevRunArgs([]), false);
});

test('parseRunningAppProcesses는 Windows tasklist CSV 출력에서 슉쇽 프로세스만 추출한다', () => {
  const csv = [
    '"System Idle Process","0","Services","0","8 K"',
    '"Shookshok.exe","11436","Console","1","45,000 K"',
    '"SCREEN-INK.EXE","22222","Console","1","40,000 K"',
    '"shookshok.exe","99999","Console","1","10,000 K"',
    '정보: 지정된 조건에 일치하는 작업이 없습니다.',
  ].join('\r\n');

  assert.deepEqual(parseRunningAppProcesses(csv, 'win32', 99999), [
    { name: 'Shookshok.exe', pid: 11436 },
    { name: 'SCREEN-INK.EXE', pid: 22222 },
  ]);
});

test('parseRunningAppProcesses는 POSIX ps 출력에서 슉쇽 프로세스만 추출한다', () => {
  const psOut = [
    '  100 /sbin/launchd',
    ' 2020 /Applications/Shookshok.app/Contents/MacOS/Shookshok',
    ' 3030 screen-ink',
    ' 4040 /tmp/screen-ink',
  ].join('\n');

  assert.deepEqual(parseRunningAppProcesses(psOut, 'darwin', 4040), [
    { name: 'Shookshok', pid: 2020 },
    { name: 'screen-ink', pid: 3030 },
  ]);
});

test('findRunningAppProcesses는 프로세스 조회 명령 실패 시 빈 배열을 돌려준다', () => {
  const found = findRunningAppProcesses({
    platform: 'win32',
    runExec: () => {
      throw new Error('tasklist unavailable');
    },
  });
  assert.deepEqual(found, []);
});

test('formatRunningAppMessage는 OS별 종료 명령과 안내를 포함한다', () => {
  const winMsg = formatRunningAppMessage([{ name: 'Shookshok.exe', pid: 11436 }], 'win32');
  assert.match(winMsg, /Shookshok\.exe \(PID 11436\)/);
  assert.match(winMsg, /Stop-Process -Id 11436 -Force/);
  assert.match(winMsg, /마우스를 올리면 사라집니다/);

  const macMsg = formatRunningAppMessage([{ name: 'Shookshok', pid: 2020 }], 'darwin');
  assert.match(macMsg, /Shookshok \(PID 2020\)/);
  assert.match(macMsg, /kill 2020/);
});

test('resolveStoreTargetDir은 store-build 포함 시 target-store를 반환하고 기존 CARGO_TARGET_DIR는 존중한다', () => {
  const expected = path.join(REPO_ROOT, 'target-store');
  assert.equal(resolveStoreTargetDir(['build', '--no-bundle', '--features', 'store-build'], {}), expected);
  assert.equal(resolveStoreTargetDir(['build', '--features=store-build,telemetry'], {}), expected);
  assert.equal(resolveStoreTargetDir(['build', '-f', 'telemetry,store-build'], { CARGO_TARGET_DIR: '' }), expected);
  assert.equal(
    resolveStoreTargetDir(['build', '--features', 'store-build,telemetry'], { CARGO_TARGET_DIR: 'D:\\custom-target' }),
    null,
  );
  assert.equal(resolveStoreTargetDir(['build', '--features', 'exe-updater,telemetry'], {}), null);
  assert.equal(resolveStoreTargetDir(['build', '--', '--features', 'store-build'], {}), null);
});

test('readDevPort는 vite 설정의 port를 읽고, 없으면 1420을 쓴다', () => {
  assert.equal(readDevPort('server: { port: 1420, strictPort: true }'), 1420);
  assert.equal(readDevPort('server: { port:5173 }'), 5173);
  assert.equal(readDevPort('server: {}'), DEV_PORT_DEFAULT);
  assert.equal(readDevPort(undefined), DEV_PORT_DEFAULT);
  const real = fs.readFileSync(path.join(APP_DIR, 'vite.config.js'), 'utf8');
  assert.equal(readDevPort(real), 1420, '실제 앱 개발 서버 포트(tauri.conf.json devUrl과 같아야 함)');
});

test('probePort는 듣고 있는 포트는 true, 닫힌 포트는 false를 돌려준다', async () => {
  const server = net.createServer();
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address();
  assert.equal(await probePort(port, '127.0.0.1'), true);
  await new Promise((resolve) => server.close(resolve));
  assert.equal(await probePort(port, '127.0.0.1'), false);
});

test('isPortBusy는 IPv4·IPv6 중 하나라도 듣고 있으면 true다', async () => {
  const seen = [];
  const probe = (port, host) => {
    seen.push(host);
    return Promise.resolve(host === '::1');
  };
  assert.equal(await isPortBusy(1420, probe), true);
  assert.deepEqual(seen.sort(), ['127.0.0.1', '::1']);
  assert.equal(await isPortBusy(1420, () => Promise.resolve(false)), false);
});

test('formatPortBusyMessage는 OS별 확인·종료 방법과 건너뛰기 변수를 안내한다', () => {
  const win = formatPortBusyMessage(1420, 'win32');
  assert.match(win, /Get-NetTCPConnection -LocalPort 1420/);
  assert.match(win, /SCREEN_INK_SKIP_PORT_CHECK=1/);
  const mac = formatPortBusyMessage(1420, 'darwin');
  assert.match(mac, /lsof -nP -iTCP:1420 -sTCP:LISTEN/);
});
