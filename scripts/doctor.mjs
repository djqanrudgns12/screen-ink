// 개발 환경 점검(맥·Windows·Linux 공통). 다른 OS에서 작업하고 pull 한 직후, 처음 설치한 뒤에 돌린다.
// 사용: npm run doctor            — 개발용 점검
//       npm run doctor -- --release — 릴리스 전 점검(Node 메이저 불일치·작업 트리 변경을 오류로 본다)
// 표시: ✓ 정상 · ! 주의(작업은 가능) · ✗ 고쳐야 함(종료 코드 1)
import { execFileSync, execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEV_PORT_DEFAULT, isPortBusy, readDevPort } from './tauri.mjs';

export const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** "v22.23.5"·"22"·"10.9.9" 같은 문자열의 첫 숫자(메이저). 못 읽으면 NaN. */
export function parseMajor(version) {
  const m = /(\d+)/.exec(String(version ?? ''));
  return m ? Number(m[1]) : Number.NaN;
}

/** 이 OS·CPU에서 `npm ci`가 깔아야 하는 Tauri CLI 네이티브 패키지 이름. 모르는 조합이면 null. */
export function expectedTauriCliPackage(platform, arch) {
  const table = {
    'darwin-arm64': '@tauri-apps/cli-darwin-arm64',
    'darwin-x64': '@tauri-apps/cli-darwin-x64',
    'win32-x64': '@tauri-apps/cli-win32-x64-msvc',
    'win32-arm64': '@tauri-apps/cli-win32-arm64-msvc',
    'win32-ia32': '@tauri-apps/cli-win32-ia32-msvc',
    'linux-x64': '@tauri-apps/cli-linux-x64-gnu',
    'linux-arm64': '@tauri-apps/cli-linux-arm64-gnu',
  };
  return table[`${platform}-${arch}`] ?? null;
}

/** `git ls-files --eol` 출력에서 작업 트리가 CRLF·혼합인 텍스트 파일 경로를 고른다. */
export function crlfPathsFromEol(eolOutput) {
  const out = [];
  for (const line of String(eolOutput ?? '').split('\n')) {
    const m = /^i\/(\S+)\s+w\/(\S+)\s+attr\/[^\t]*\t(.+)$/.exec(line);
    if (!m) continue;
    const [, index, work, file] = m;
    if (index === '-text' || work === '-text') continue;
    if (work === 'crlf' || work === 'mixed') out.push(file);
  }
  return out;
}

/** Node·npm 버전 판정. 저장소 기준은 `.nvmrc`의 메이저(출시 CI와 같음). */
export function judgeNode({ nodeVersion, npmVersion, wantMajor, release }) {
  const results = [];
  const have = parseMajor(nodeVersion);
  if (!Number.isFinite(wantMajor)) {
    results.push({ level: 'warn', title: '.nvmrc가 없어 Node 기준을 알 수 없어요' });
  } else if (have === wantMajor) {
    results.push({ level: 'ok', title: `Node ${nodeVersion} (기준 ${wantMajor}.x)` });
  } else {
    results.push({
      level: release ? 'error' : 'warn',
      title: `Node ${nodeVersion} — 저장소 기준은 ${wantMajor}.x(출시 CI와 같음)`,
      fix: `fnm install ${wantMajor} 뒤 이 폴더에서 새 셸을 열면 자동으로 바뀌어요(fnm use ${wantMajor}). 릴리스 빌드는 반드시 ${wantMajor}.x`,
    });
  }
  const npmMajor = parseMajor(npmVersion);
  if (Number.isFinite(npmMajor) && Number.isFinite(wantMajor) && have !== wantMajor) {
    results.push({
      level: 'warn',
      title: `npm ${npmVersion} — package-lock.json을 바꾸는 'npm install <패키지>'는 Node ${wantMajor}의 npm으로만 해요`,
      fix: '평소 설치는 npm ci(잠금 파일을 바꾸지 않음)',
    });
  }
  return results;
}

/** 작업 트리를 LF로 다시 받는 명령. Windows PowerShell 5.1은 `&&`를 모르므로 두 줄로 안내한다. */
export function crlfFixCommand(platform) {
  const steps = ['git rm -r --cached -q .', 'git reset --hard'];
  const head = '고친 내용을 먼저 커밋하거나 git stash로 보관한 뒤';
  return platform === 'win32' ? `${head} 한 줄씩: ${steps.join('  →  ')}` : `${head} ${steps.join(' && ')}`;
}

/** 생성물 검사 결과. 작업 트리가 CRLF면 바이트 비교가 틀어지므로 오류 대신 '줄 끝 먼저'로 안내한다. */
export function judgeGenerated({ title, passed, fix, crlfCount }) {
  if (passed) return { level: 'ok', title };
  if (crlfCount > 0) {
    return { level: 'warn', title: `${title} 비교 실패 — 작업 트리의 CRLF 때문일 수 있어요`, fix: '줄 끝을 먼저 정리한 뒤 npm run doctor를 다시' };
  }
  return { level: 'error', title: `${title}이 원본과 달라요`, fix };
}

export const LINUX_APT_INSTALL_ONE_LINER =
  'sudo apt install -y pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev';

export const LINUX_DNF_INSTALL_ONE_LINER =
  'sudo dnf install -y pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel librsvg2-devel libxdo-devel';

/** Linux에서 Tauri 2 빌드에 필요한 시스템 개발 패키지를 pkg-config 기준으로 점검한다. */
export function judgeLinuxPackages({ hasPkgConfig, hasPkg }) {
  if (!hasPkgConfig) {
    return [
      {
        level: 'error',
        title: 'pkg-config를 찾지 못했어요(Tauri 2 Linux 시스템 패키지 점검 불가)',
        fix: `${LINUX_APT_INSTALL_ONE_LINER} (Fedora: ${LINUX_DNF_INSTALL_ONE_LINER})`,
      },
    ];
  }
  const checks = [
    { label: 'webkit2gtk-4.1', anyOf: ['webkit2gtk-4.1'] },
    { label: 'gtk+-3.0', anyOf: ['gtk+-3.0'] },
    { label: 'ayatana-appindicator3-0.1(또는 appindicator3-0.1)', anyOf: ['ayatana-appindicator3-0.1', 'appindicator3-0.1'] },
    { label: 'librsvg-2.0', anyOf: ['librsvg-2.0'] },
    { label: 'xdo', anyOf: ['xdo'] },
  ];
  const missing = checks.filter((c) => !c.anyOf.some((pkg) => Boolean(hasPkg(pkg)))).map((c) => c.label);
  if (missing.length > 0) {
    return [
      {
        level: 'error',
        title: `Tauri 2 Linux 개발 패키지 누락: ${missing.join(', ')}`,
        fix: `${LINUX_APT_INSTALL_ONE_LINER} (Fedora: ${LINUX_DNF_INSTALL_ONE_LINER})`,
      },
    ];
  }
  return [
    {
      level: 'ok',
      title: 'Tauri 2 Linux 시스템 패키지(webkit2gtk-4.1·gtk+-3.0·appindicator·librsvg-2.0·xdo)',
    },
  ];
}

/** WSL 환경 감지 시 /mnt/* 마운트 I/O 지연과 Windows .exe 혼용 stdin 주의사항을 참고(info)로 안내한다. */
export function detectWslAdvisory({ platform, env = {}, procVersion = '', repoRoot = '' }) {
  if (platform !== 'linux') return [];
  const distro = String(env?.WSL_DISTRO_NAME ?? '').trim();
  const isWsl = Boolean(distro) || /microsoft/i.test(String(procVersion ?? ''));
  if (!isWsl) return [];
  const label = distro ? `WSL(${distro})` : 'WSL';
  const normalizedRoot = String(repoRoot ?? '').replace(/\\/g, '/');
  const onWindowsMount = /^\/mnt\/[a-zA-Z](\/|$)/.test(normalizedRoot);
  return [
    {
      level: 'info',
      title: onWindowsMount
        ? `${label} 환경 — Windows 드라이브 마운트(${normalizedRoot}) 위 작업은 target/·git 스캔 등 파일 I/O 지연이 클 수 있어요(네이티브 ext4 경로 또는 Windows 도구 권장)`
        : `${label} 환경 — Linux 파일시스템 경로에서 작업 중 (/mnt/c 등 Windows 드라이브 마운트 위 작업 시에는 I/O 지연에 유의)`,
      detail:
        "WSL 셸에서 Windows .exe 도구(cargo.exe·git.exe·cmd.exe 등)를 호출할 때는 표준 입력 대기 멈춤을 막기 위해 명령 끝에 '< /dev/null'을 붙이세요.",
    },
  ];
}

/** 결과 목록을 화면 줄과 집계로 바꾼다. */
export function summarize(results) {
  const mark = { ok: '✓', warn: '!', error: '✗', info: '·' };
  const lines = [];
  let errors = 0;
  let warnings = 0;
  for (const r of results) {
    if (r.level === 'error') errors += 1;
    if (r.level === 'warn') warnings += 1;
    lines.push(`${mark[r.level] ?? '·'} ${r.title}`);
    if (r.detail) lines.push(`    ${r.detail}`);
    if (r.fix && r.level !== 'ok') lines.push(`    → ${r.fix}`);
  }
  lines.push('');
  lines.push(`요약: 고칠 것 ${errors} · 주의 ${warnings}`);
  return { errors, warnings, lines };
}

function run(cmd, args, opts = {}) {
  try {
    return execFileSync(cmd, args, {
      cwd: REPO_ROOT,
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'pipe'],
      timeout: 60_000,
      windowsHide: true,
      ...opts,
    }).trim();
  } catch (err) {
    return { failed: true, stdout: String(err?.stdout ?? ''), stderr: String(err?.stderr ?? ''), message: err?.message };
  }
}

const ok = (v) => typeof v === 'string';

/**
 * 맥·Linux에서 Windows 대상 교차 검사(bash scripts/check-windows.sh)를 끝까지 돌릴 수 있는지 판정한다.
 * 스크립트가 플러그인·앱까지 검사하는 조건(대상 · cargo-xwin · llvm-rc · C 컴파일러)을 모두 갖췄을 때만 ✓다.
 * 하나라도 없으면 맥은 주의(Windows 전용 오류를 push 전에 못 잡음), Linux는 선택 안내로 둔다.
 * @param {{ platform: string, hasWinTarget: boolean, hasXwin: boolean, hasLlvmRc: boolean, hasClangCl: boolean, cc?: string }} p
 */
export function judgeWindowsCrossCheck({ platform, hasWinTarget, hasXwin, hasLlvmRc, hasClangCl, cc = 'clang-cl' }) {
  const mac = platform === 'darwin';
  if (hasWinTarget && hasXwin && hasLlvmRc && hasClangCl) {
    return {
      level: 'ok',
      title: mac
        ? 'Windows 대상 사전 검사 가능(bash scripts/check-windows.sh가 플러그인까지 검사)'
        : 'Windows 대상 교차 검사 가능(bash scripts/check-windows.sh)',
    };
  }
  const missingLlvm = [!hasLlvmRc && 'llvm-rc', !hasClangCl && cc].filter(Boolean);
  const steps = [];
  if (!hasWinTarget) steps.push('rustup target add x86_64-pc-windows-msvc');
  if (missingLlvm.length) steps.push(mac ? 'brew install llvm' : 'sudo apt install -y clang llvm lld');
  if (!hasXwin) steps.push('cargo install --locked cargo-xwin');
  const fix = steps.join(' && ') + (hasXwin ? '' : ' (cargo-xwin은 첫 실행 때 Microsoft CRT·SDK를 내려받아요)');
  if (!mac) {
    const needs = [!hasWinTarget && 'x86_64-pc-windows-msvc 대상', !hasXwin && 'cargo-xwin', ...missingLlvm].filter(Boolean);
    return { level: 'info', title: `Linux에서 Windows 교차 검사를 돌리려면 ${needs.join('·')}이(가) 필요해요(선택)`, fix };
  }
  return {
    level: 'warn',
    title: missingLlvm.length
      ? `맥에서 Windows 대상 검사에 필요한 ${missingLlvm.join('·')}이(가) 없어 bash scripts/check-windows.sh가 바로 멈춰요`
      : '맥에서 Windows 대상 검사가 플러그인·앱 크레이트를 건너뛰어요',
    detail: 'OS 분기 코드가 가장 많은 tauri-plugin-screen-ink가 빠지면, Windows에서만 나는 오류를 push 전에 못 잡아요.',
    fix,
  };
}

/** PATH(와 추가 폴더)에 실행 파일이 있는지 — 실행하지 않고 파일만 본다(check-windows.sh의 command -v와 같은 판정). */
function hasExecutable(name, extraDirs = []) {
  const dirs = [...extraDirs, ...String(process.env.PATH ?? '').split(path.delimiter)].filter(Boolean);
  return dirs.some((dir) => {
    try {
      fs.accessSync(path.join(dir, name), fs.constants.X_OK);
      return true;
    } catch {
      return false;
    }
  });
}

/** `npm run doctor`로 실행하면 npm이 넘겨 주는 user agent에서, 아니면 직접 물어 npm 버전을 얻는다. */
export function npmVersionFromUserAgent(ua) {
  const m = /\bnpm\/(\d+\.\d+\.\d+)/.exec(String(ua ?? ''));
  return m ? m[1] : '';
}

function readNpmVersion() {
  const fromUa = npmVersionFromUserAgent(process.env.npm_config_user_agent);
  if (fromUa) return fromUa;
  // Windows의 npm은 .cmd라 셸 없이 실행할 수 없다(Node 20.12+). 인자 없는 한 줄 명령으로 묻는다.
  try {
    return execSync('npm --version', { cwd: REPO_ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], timeout: 20_000, windowsHide: true }).trim();
  } catch {
    return '';
  }
}

async function collect({ release }) {
  const results = [];
  const platform = process.platform;

  if (platform === 'linux') {
    let procVersion = '';
    try {
      procVersion = fs.readFileSync('/proc/version', 'utf8');
    } catch {
      /* /proc 없음 */
    }
    results.push(
      ...detectWslAdvisory({
        platform,
        env: process.env,
        procVersion,
        repoRoot: REPO_ROOT,
      }),
    );
  }

  // 1) Node·npm
  let wantMajor = Number.NaN;
  try {
    wantMajor = parseMajor(fs.readFileSync(path.join(REPO_ROOT, '.nvmrc'), 'utf8'));
  } catch {
    /* 없음 */
  }
  const npmVersion = readNpmVersion();
  results.push(...judgeNode({ nodeVersion: process.versions.node, npmVersion, wantMajor, release }));

  // 2) node_modules가 이 OS 것인지
  const nm = path.join(REPO_ROOT, 'node_modules');
  if (!fs.existsSync(nm)) {
    results.push({ level: 'error', title: 'node_modules가 없어요', fix: 'npm ci' });
  } else {
    const pkg = expectedTauriCliPackage(platform, process.arch);
    if (pkg && !fs.existsSync(path.join(nm, ...pkg.split('/')))) {
      results.push({
        level: 'error',
        title: `${pkg}가 없어요 — 다른 OS에서 설치한 node_modules이거나 설치가 덜 됐어요`,
        fix: 'node_modules를 지우고 npm ci',
      });
    } else {
      results.push({ level: 'ok', title: `node_modules (${platform}-${process.arch})` });
    }
  }

  // 3) git 상태: 줄 끝·잠금 파일·생성물·무시 목록
  const eol = run('git', ['ls-files', '--eol']);
  let crlfCount = 0;
  if (ok(eol)) {
    const crlf = crlfPathsFromEol(eol);
    crlfCount = crlf.length;
    if (crlf.length > 0) {
      results.push({
        level: 'error',
        title: `작업 트리에 CRLF 텍스트 파일 ${crlf.length}개(예: ${crlf.slice(0, 3).join(', ')})`,
        detail: '저장소 규칙은 LF(.gitattributes). 생성기 바이트 비교·셸 스크립트가 깨질 수 있어요.',
        fix: `${crlfFixCommand(platform)} (또는 해당 파일만 git checkout -- <파일>)`,
      });
    } else {
      results.push({ level: 'ok', title: '줄 끝(작업 트리 텍스트 파일 모두 LF)' });
    }
  }
  const lock = run('git', ['status', '--porcelain', '--', 'package-lock.json']);
  if (ok(lock) && lock !== '') {
    results.push({
      level: 'warn',
      title: 'package-lock.json이 바뀌어 있어요',
      fix: '의존성을 일부러 바꾼 게 아니면 git checkout -- package-lock.json 뒤 npm ci',
    });
  }
  const gen = run('git', [
    'status',
    '--porcelain',
    '--untracked-files=all',
    '-- ',
    'crates/tauri-plugin-screen-ink/permissions',
    'crates/tauri-plugin-screen-ink/schemas',
  ].map((s) => s.trim()));
  if (ok(gen) && gen !== '') {
    results.push({
      level: 'warn',
      title: '권한 생성물(permissions·schemas)이 바뀌었거나 새로 생겼어요',
      fix: '명령을 바꿨다면 생성물도 함께 커밋(cargo check -p tauri-plugin-screen-ink가 다시 만들어요)',
    });
  }
  const ignored = run('git', ['check-ignore', '-q', 'target-store/']);
  if (!ok(ignored)) {
    results.push({ level: 'error', title: 'target-store/가 .gitignore에 없어요', fix: '.gitignore에 /target-*/ 추가' });
  }
  if (release) {
    const dirty = run('git', ['status', '--porcelain']);
    if (ok(dirty) && dirty !== '') {
      results.push({ level: 'error', title: '릴리스 전인데 작업 트리에 변경이 있어요', fix: '커밋하거나 정리한 뒤 다시' });
    }
  }

  // 4) 생성물 최신 여부(원본만 고치고 생성 명령을 안 돌린 경우)
  for (const [title, script, fix] of [
    ['i18n(ko.json·en.json)', ['scripts/i18n-build.mjs', '--check'], 'npm run i18n'],
    ['단축키 카탈로그(catalog-v1.json)', ['scripts/extract-shortcut-data.mjs', '--check'], 'npm run shortcuts:data'],
  ]) {
    const r = run(process.execPath, script);
    results.push(judgeGenerated({ title, passed: ok(r), fix, crlfCount }));
  }

  // 5) Rust 도구와 교차 OS 사전 검사 도구 (+ Linux 시스템 패키지)
  if (platform === 'linux') {
    const hasPkgConfig = ok(run('pkg-config', ['--version']));
    results.push(
      ...judgeLinuxPackages({
        hasPkgConfig,
        hasPkg: (name) => ok(run('pkg-config', ['--exists', name])),
      }),
    );
  }

  const rustc = run('rustc', ['--version']);
  if (!ok(rustc)) {
    results.push({ level: 'error', title: 'rustc를 찾지 못했어요', fix: 'rustup 설치(https://rustup.rs)' });
  } else {
    results.push({ level: 'ok', title: rustc });
    if (platform === 'darwin' || platform === 'linux') {
      const targets = run('rustup', ['target', 'list', '--installed']);
      const hasWinTarget = ok(targets) && targets.split('\n').includes('x86_64-pc-windows-msvc');
      const hasXwin = ok(run('cargo', ['xwin', '--version']));
      // check-windows.sh와 같은 PATH: Homebrew llvm·rustup, ~/.cargo/bin, ~/.local/bin
      const brewPrefix = run('brew', ['--prefix']);
      const home = process.env.HOME ?? '';
      const extraDirs = [
        ...(ok(brewPrefix) && brewPrefix ? [path.join(brewPrefix, 'opt', 'llvm', 'bin')] : []),
        ...(home ? [path.join(home, '.cargo', 'bin'), path.join(home, '.local', 'bin')] : []),
      ];
      const cc = process.env.CC_x86_64_pc_windows_msvc || 'clang-cl';
      results.push(
        judgeWindowsCrossCheck({
          platform,
          hasWinTarget,
          hasXwin,
          hasLlvmRc: hasExecutable('llvm-rc', extraDirs),
          hasClangCl: hasExecutable(cc, extraDirs),
          cc,
        }),
      );
    } else if (platform === 'win32') {
      results.push({
        level: 'info',
        title: 'Windows에서는 macOS 대상 로컬 검사가 불가해요 — PR의 macos CI 잡을 통과해야 main에 들어가요',
      });
    }
  }

  // 6) 개발 서버 포트
  let port = DEV_PORT_DEFAULT;
  try {
    port = readDevPort(fs.readFileSync(path.join(REPO_ROOT, 'apps', 'screen-ink', 'vite.config.js'), 'utf8'));
  } catch {
    /* 기본값 */
  }
  if (await isPortBusy(port)) {
    results.push({
      level: 'warn',
      title: `개발 서버 포트 ${port}를 다른 프로세스가 쓰고 있어요(npm run app:dev가 실패해요)`,
      fix:
        platform === 'win32'
          ? `Get-NetTCPConnection -LocalPort ${port} -State Listen 로 프로세스를 찾아 종료`
          : `lsof -nP -iTCP:${port} -sTCP:LISTEN 로 PID를 찾아 kill`,
    });
  } else {
    results.push({ level: 'ok', title: `개발 서버 포트 ${port} 비어 있음` });
  }
  return results;
}

const isMain = Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const release = process.argv.includes('--release');
  console.log(`슉쇽 개발 환경 점검 (${process.platform}-${process.arch}${release ? ', 릴리스' : ''})`);
  const { errors, lines } = summarize(await collect({ release }));
  console.log(lines.join('\n'));
  process.exit(errors > 0 ? 1 : 0);
}
