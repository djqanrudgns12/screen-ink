import { matchesGlob } from 'node:path';
import { expect, test, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { createTauriClient } from '@screen-ink/client/tauri';
import App from '../../../../apps/screen-ink/src/App.svelte';

const capabilities = Object.values(import.meta.glob(
  '../../../../apps/screen-ink/src-tauri/capabilities/*.json',
  { eager: true, import: 'default' },
));

test.each(['ink-rec-frame', 'ink-rec-frame-1'])('%s 창에서 쓰는 IPC만 허용한다', async (label) => {
  const permissions = capabilities
    .filter((cap) => cap.windows?.some((pattern) => matchesGlob(label, pattern)))
    .flatMap((cap) => cap.permissions);
  const used = new Set();
  const listeners = new Map();
  mockWindows(label);
  mockIPC((cmd, args) => {
    const [plugin, name] = cmd.slice('plugin:'.length).split('|');
    const namespace = plugin === 'event' ? 'core:event' : plugin;
    used.add(`${namespace}:allow-${name.replaceAll('_', '-')}`);
    if (cmd === 'plugin:event|listen') {
      expect(args.target.label).toBe(label);
      listeners.set(args.event, args.handler);
      return args.handler;
    }
    return null;
  });
  try {
    const client = createTauriClient({ view: 'recframe' });
    const frame = render(App, { props: { client, view: 'recframe' } });
    expect([...listeners.keys()].sort()).toEqual(['screen-ink://recframe', 'screen-ink://state']);
    window.__TAURI_INTERNALS__.runCallback(listeners.get('screen-ink://recframe'), {
      payload: { x: 10, y: 20, width: 320, height: 240 },
    });
    await vi.waitFor(() => expect(frame.container.querySelector('.ink-rec-frame')).toBeTruthy());
    await client.uiLog('warn', 'frame');
    frame.unmount();
    await vi.waitFor(() => expect(used.has('core:event:allow-unlisten')).toBe(true));
    expect(permissions.sort()).toEqual([...used].sort());
  } finally {
    clearMocks();
  }
});
