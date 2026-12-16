import { fireEvent, render } from '@testing-library/svelte';
import { createFakeClient } from '@screen-ink/client/fake';
import { tick } from 'svelte';
import { expect, test, vi } from 'vitest';
import Switch from '../lib/components/Switch.svelte';
import OnboardingWizard from '../lib/screens/OnboardingWizard.svelte';
import TrayPopoverScreen from '../lib/screens/TrayPopoverScreen.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

test('비바인딩 Switch 클릭 시 부모 처리기가 실패해 checked prop이 false로 유지되면 스위치 표시도 false를 유지한다', async () => {
  const calls = [];
  const { getByRole } = render(Switch, {
    props: {
      checked: false,
      ariaLabel: '자동 실행',
      onCheckedChange: (next) => {
        calls.push(next);
        // 부모 갱신 실패 시뮬레이션: checked prop은 여전히 false
      },
    },
  });
  await tick();

  const btn = getByRole('switch');
  expect(btn.getAttribute('aria-checked')).toBe('false');

  btn.click();
  await tick();

  expect(calls).toEqual([true]);
  expect(btn.getAttribute('aria-checked')).toBe('false');
});

test('TrayPopoverScreen 단축키 Switch가 setHotkeysEnabled 거부 시 직전 값으로 복원되고 getState로 재동기한다', async () => {
  const client = createFakeClient();
  await flushClientState();
  const getStateSpy = vi.spyOn(client, 'getState');
  client.setHotkeysEnabled = vi.fn(async () => {
    throw new Error('hotkey toggle denied');
  });

  const { getByRole } = renderWithClient(TrayPopoverScreen, { client });
  await flushClientState();
  const initialGetStateCalls = getStateSpy.mock.calls.length;

  const sw = getByRole('switch');
  expect(sw.getAttribute('aria-checked')).toBe('true');

  await fireEvent.click(sw);
  await flushClientState();

  expect(client.setHotkeysEnabled).toHaveBeenCalledWith(false);
  expect(sw.getAttribute('aria-checked')).toBe('true');
  expect(getStateSpy.mock.calls.length).toBe(initialGetStateCalls + 1);
});

test('OnboardingWizard 닫기 명령이 실패하면 onClose를 보류하고 getState 재동기 후 재시도 성공 시 닫는다', async () => {
  const client = createFakeClient();
  const realRun = client.run.bind(client);
  let failCloseOnce = true;
  client.run = vi.fn(async (action, arg, opts) => {
    if (action === 'wizard.close' && failCloseOnce) {
      failCloseOnce = false;
      throw new Error('close ipc busy');
    }
    return realRun(action, arg, opts);
  });
  const getStateSpy = vi.spyOn(client, 'getState');
  const onClose = vi.fn();

  const { container } = renderWithClient(OnboardingWizard, {
    client,
    props: { initialStep: 0, replay: true, replayNonce: 1, onClose },
  });
  await flushClientState();
  const beforeCloseGetState = getStateSpy.mock.calls.length;

  const closeBtn = container.querySelector('.wiz-close-btn');
  expect(closeBtn).toBeTruthy();

  await fireEvent.click(closeBtn);
  await flushClientState();

  expect(onClose).not.toHaveBeenCalled();
  expect(getStateSpy.mock.calls.length).toBe(beforeCloseGetState + 1);

  await fireEvent.click(closeBtn);
  await flushClientState();
  expect(onClose).toHaveBeenCalledTimes(1);
});
