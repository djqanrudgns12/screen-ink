import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createServer } from 'node:net';
import { join } from 'node:path';

/**
 * 로컬 호스트에서 사용 가능한 임시 TCP 포트를 찾는다.
 * @param {number} [fallbackPort=5193]
 * @returns {Promise<number>}
 */
export async function findFreePort(fallbackPort = 5193) {
  return new Promise((res, rej) => {
    const srv = createServer();
    srv.unref();
    srv.on('error', rej);
    srv.listen(0, '127.0.0.1', () => {
      const addr = srv.address();
      const port = typeof addr === 'object' && addr ? addr.port : fallbackPort;
      srv.close(() => res(port));
    });
  });
}

/**
 * 지정된 HTTP URL이 2xx 응답을 줄 때까지 폴링한다.
 * @param {string} url
 * @param {number} [timeoutMs=25000]
 * @param {number} [intervalMs=150]
 */
export async function waitForHttp(url, timeoutMs = 25000, intervalMs = 150) {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const r = await fetch(url);
      if (r.ok) return;
    } catch {
      // 서버 기동 대기
    }
    await new Promise((r) => setTimeout(r, intervalMs));
  }
  throw new Error(`Vite 미리보기 서버 응답 시간 초과: ${url}`);
}

/**
 * Node로 Vite CLI를 직접 기동하고, 정상/강제 종료용 stop 핸들을 반환한다.
 * @param {{ port: number, rootDir: string, cwd?: string }} opts
 */
export function startViteServer({ port, rootDir, cwd = join(rootDir, 'packages', 'ink-ui') }) {
  const viteJs = join(rootDir, 'node_modules', 'vite', 'bin', 'vite.js');
  if (!existsSync(viteJs)) {
    throw new Error(`Vite 실행 파일 없음: ${viteJs}`);
  }
  const child = spawn(
    process.execPath,
    [viteJs, '--host', '127.0.0.1', '--port', String(port), '--strictPort'],
    {
      cwd,
      stdio: ['ignore', 'pipe', 'pipe'],
      env: { ...process.env, BROWSER: 'none' },
    },
  );
  let logs = '';
  child.stdout?.on('data', (d) => {
    logs += d.toString();
  });
  child.stderr?.on('data', (d) => {
    logs += d.toString();
  });
  return {
    child,
    getLogs: () => logs,
    stop: async () => {
      if (child.exitCode !== null || child.killed) return;
      child.kill('SIGTERM');
      await new Promise((r) => {
        const t = setTimeout(() => {
          try {
            child.kill('SIGKILL');
          } catch {
            // 무시
          }
          r();
        }, 3000);
        child.once('exit', () => {
          clearTimeout(t);
          r();
        });
      });
    },
  };
}
