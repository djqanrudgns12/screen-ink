import test from 'node:test';
import assert from 'node:assert/strict';
import {
  crlfFixCommand,
  crlfPathsFromEol,
  detectWslAdvisory,
  expectedTauriCliPackage,
  judgeGenerated,
  judgeLinuxPackages,
  judgeNode,
  judgeWindowsCrossCheck,
  npmVersionFromUserAgent,
  parseMajor,
  summarize,
} from './doctor.mjs';

test('parseMajor는 v접두·점 버전·줄바꿈이 있어도 메이저를 읽는다', () => {
  assert.equal(parseMajor('v22.23.5'), 22);
  assert.equal(parseMajor('22\n'), 22);
  assert.equal(parseMajor('10.9.9'), 10);
  assert.ok(Number.isNaN(parseMajor('')));
  assert.ok(Number.isNaN(parseMajor(undefined)));
});

test('expectedTauriCliPackage는 OS·CPU별 Tauri CLI 네이티브 패키지를 고른다', () => {
  assert.equal(expectedTauriCliPackage('darwin', 'arm64'), '@tauri-apps/cli-darwin-arm64');
  assert.equal(expectedTauriCliPackage('win32', 'x64'), '@tauri-apps/cli-win32-x64-msvc');
  assert.equal(expectedTauriCliPackage('linux', 'x64'), '@tauri-apps/cli-linux-x64-gnu');
  assert.equal(expectedTauriCliPackage('aix', 'ppc64'), null);
});

test('crlfPathsFromEol은 작업 트리 CRLF·혼합 텍스트만 고르고 바이너리·LF는 뺀다', () => {
  const out = [
    'i/lf    w/lf    attr/text=auto eol=lf \tAGENTS.md',
    'i/lf    w/crlf  attr/text=auto eol=lf \tscripts/check-windows.sh',
    'i/lf    w/mixed attr/                 \tdocs/a b.md',
    'i/-text w/-text attr/-text            \tapps/screen-ink/src-tauri/icons/icon.ico',
    'i/none  w/none  attr/                 \tempty.txt',
    '',
  ].join('\n');
  assert.deepEqual(crlfPathsFromEol(out), ['scripts/check-windows.sh', 'docs/a b.md']);
  assert.deepEqual(crlfPathsFromEol(''), []);
});

test('judgeNode는 기준 메이저와 다르면 개발은 주의, 릴리스는 오류로 본다', () => {
  const same = judgeNode({ nodeVersion: '22.23.5', npmVersion: '10.9.9', wantMajor: 22, release: true });
  assert.deepEqual(
    same.map((r) => r.level),
    ['ok'],
  );
  const dev = judgeNode({ nodeVersion: '26.13.1', npmVersion: '11.20.0', wantMajor: 22, release: false });
  assert.deepEqual(
    dev.map((r) => r.level),
    ['warn', 'warn'],
  );
  assert.match(dev[0].fix, /fnm install 22/);
  const rel = judgeNode({ nodeVersion: '26.13.1', npmVersion: '11.20.0', wantMajor: 22, release: true });
  assert.equal(rel[0].level, 'error');
  const noRc = judgeNode({ nodeVersion: '22.1.0', npmVersion: '10.0.0', wantMajor: Number.NaN, release: false });
  assert.equal(noRc[0].level, 'warn');
});

test('npmVersionFromUserAgent는 npm이 넘기는 user agent에서 버전을 읽는다', () => {
  assert.equal(npmVersionFromUserAgent('npm/10.9.9 node/v22.23.5 darwin arm64 workspaces/false'), '10.9.9');
  assert.equal(npmVersionFromUserAgent('pnpm/9.0.0 npm/? node/v22'), '');
  assert.equal(npmVersionFromUserAgent(undefined), '');
});

test('summarize는 오류·주의 수를 세고 고칠 방법은 문제 항목에만 붙인다', () => {
  const { errors, warnings, lines } = summarize([
    { level: 'ok', title: 'A', fix: '보이면 안 됨' },
    { level: 'warn', title: 'B', fix: 'b 고치기' },
    { level: 'error', title: 'C', detail: '자세히', fix: 'c 고치기' },
    { level: 'info', title: 'D' },
  ]);
  assert.equal(errors, 1);
  assert.equal(warnings, 1);
  assert.ok(!lines.join('\n').includes('보이면 안 됨'));
  assert.ok(lines.includes('    → b 고치기'));
  assert.ok(lines.includes('    자세히'));
  assert.equal(lines.at(-1), '요약: 고칠 것 1 · 주의 1');
});

test('crlfFixCommand는 Windows PowerShell 5.1에서 &&를 쓰지 않고 두 줄로 안내한다', () => {
  const win = crlfFixCommand('win32');
  assert.ok(!win.includes('&&'), 'PowerShell 5.1은 &&를 모른다');
  assert.match(win, /git rm -r --cached -q \./);
  assert.match(win, /git reset --hard/);
  assert.match(win, /git stash/);
  assert.match(crlfFixCommand('darwin'), /git rm -r --cached -q \. && git reset --hard/);
});

test('judgeGenerated는 작업 트리가 CRLF면 생성물 비교 실패를 오류 대신 줄 끝 먼저로 안내한다', () => {
  assert.equal(judgeGenerated({ title: 'A', passed: true, fix: 'x', crlfCount: 9 }).level, 'ok');
  const masked = judgeGenerated({ title: 'A', passed: false, fix: 'npm run a', crlfCount: 9 });
  assert.equal(masked.level, 'warn');
  assert.match(masked.title, /CRLF/);
  const real = judgeGenerated({ title: 'A', passed: false, fix: 'npm run a', crlfCount: 0 });
  assert.equal(real.level, 'error');
  assert.equal(real.fix, 'npm run a');
});

test('judgeLinuxPackages는 Tauri 2 필수 패키지와 appindicator 대체 패키지를 점검하고 한 줄 설치 명령을 안내한다', () => {
  const noPkgCfg = judgeLinuxPackages({ hasPkgConfig: false, hasPkg: () => false });
  assert.equal(noPkgCfg[0].level, 'error');
  assert.match(noPkgCfg[0].fix, /sudo apt install -y pkg-config libwebkit2gtk-4\.1-dev/);

  const ayatanaSet = new Set(['webkit2gtk-4.1', 'gtk+-3.0', 'ayatana-appindicator3-0.1', 'librsvg-2.0', 'xdo']);
  const okAyatana = judgeLinuxPackages({ hasPkgConfig: true, hasPkg: (name) => ayatanaSet.has(name) });
  assert.equal(okAyatana[0].level, 'ok');

  const legacyIndicatorSet = new Set(['webkit2gtk-4.1', 'gtk+-3.0', 'appindicator3-0.1', 'librsvg-2.0', 'xdo']);
  const okLegacy = judgeLinuxPackages({ hasPkgConfig: true, hasPkg: (name) => legacyIndicatorSet.has(name) });
  assert.equal(okLegacy[0].level, 'ok');

  const missingSome = judgeLinuxPackages({
    hasPkgConfig: true,
    hasPkg: (name) => name === 'gtk+-3.0' || name === 'librsvg-2.0',
  });
  assert.equal(missingSome[0].level, 'error');
  assert.match(missingSome[0].title, /webkit2gtk-4\.1/);
  assert.match(missingSome[0].title, /xdo/);
  assert.match(missingSome[0].fix, /libwebkit2gtk-4\.1-dev/);
});

test('detectWslAdvisory는 Linux WSL 환경에서만 info 수준 참고를 내고 Windows 네이티브 결과에는 영향을 주지 않는다', () => {
  assert.deepEqual(
    detectWslAdvisory({
      platform: 'win32',
      env: { WSL_DISTRO_NAME: 'Ubuntu' },
      procVersion: 'Linux version 5.15.0-microsoft-standard-WSL2',
      repoRoot: 'C:\\repo',
    }),
    [],
  );
  assert.deepEqual(
    detectWslAdvisory({
      platform: 'linux',
      env: {},
      procVersion: 'Linux version 6.8.0-generic (buildd@lcy02)',
      repoRoot: '/home/dev/repo',
    }),
    [],
  );

  const mnt = detectWslAdvisory({
    platform: 'linux',
    env: { WSL_DISTRO_NAME: 'Ubuntu-24.04' },
    procVersion: '',
    repoRoot: '/mnt/c/work/project',
  });
  assert.equal(mnt.length, 1);
  assert.equal(mnt[0].level, 'info');
  assert.match(mnt[0].title, /Windows 드라이브 마운트/);
  assert.match(mnt[0].detail, /< \/dev\/null/);
  assert.equal(summarize(mnt).errors, 0);
  assert.equal(summarize(mnt).warnings, 0);

  const procOnly = detectWslAdvisory({
    platform: 'linux',
    env: {},
    procVersion: 'Linux version 5.15.167.4-microsoft-standard-WSL2',
    repoRoot: '/home/dev/project',
  });
  assert.equal(procOnly.length, 1);
  assert.equal(procOnly[0].level, 'info');
  assert.match(procOnly[0].detail, /< \/dev\/null/);
});

test('judgeWindowsCrossCheck는 대상·cargo-xwin·llvm-rc·clang-cl을 모두 갖춰야 교차 검사 가능(✓)으로 본다', () => {
  const all = { hasWinTarget: true, hasXwin: true, hasLlvmRc: true, hasClangCl: true };
  for (const platform of ['darwin', 'linux']) {
    assert.equal(judgeWindowsCrossCheck({ platform, ...all }).level, 'ok');
  }

  // 대상·cargo-xwin만 있고 LLVM 도구가 없으면 check-windows.sh가 바로 멈추므로 ✓가 아니다
  const noLlvmMac = judgeWindowsCrossCheck({ platform: 'darwin', ...all, hasLlvmRc: false, hasClangCl: false });
  assert.equal(noLlvmMac.level, 'warn');
  assert.match(noLlvmMac.title, /llvm-rc·clang-cl/);
  assert.match(noLlvmMac.fix, /brew install llvm/);
  assert.doesNotMatch(noLlvmMac.fix, /cargo-xwin/);

  const noClangLinux = judgeWindowsCrossCheck({ platform: 'linux', ...all, hasClangCl: false });
  assert.equal(noClangLinux.level, 'info', 'Linux는 선택 안내로 두어 주의 수를 늘리지 않는다');
  assert.match(noClangLinux.title, /clang-cl/);
  assert.doesNotMatch(noClangLinux.title, /llvm-rc/);
  assert.match(noClangLinux.fix, /sudo apt install -y clang llvm lld/);

  // C 컴파일러를 바꿔 쓰면 그 이름으로 안내한다(check-windows.sh의 CC_x86_64_pc_windows_msvc와 같음)
  const customCc = judgeWindowsCrossCheck({ platform: 'linux', ...all, hasClangCl: false, cc: 'clang-cl-18' });
  assert.match(customCc.title, /clang-cl-18/);

  // cargo-xwin·대상이 없으면 설치 순서를 한 줄로
  const bare = judgeWindowsCrossCheck({ platform: 'darwin', hasWinTarget: false, hasXwin: false, hasLlvmRc: true, hasClangCl: true });
  assert.equal(bare.level, 'warn');
  assert.match(bare.title, /건너뛰어요/);
  assert.match(bare.fix, /^rustup target add x86_64-pc-windows-msvc && cargo install --locked cargo-xwin/);

  // 주의·오류 집계: Linux 미설치는 고칠 것·주의 0을 유지한다
  const { errors, warnings } = summarize([noClangLinux]);
  assert.equal(errors, 0);
  assert.equal(warnings, 0);
});
