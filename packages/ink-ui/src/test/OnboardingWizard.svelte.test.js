// OnboardingWizard.svelte 런타임 시험(L2):
// - 최초 실행(!replay)에서 getState 후 1회만 `wizard.rendered` 전송
// - 초기 IPC getState() 실패 시 최대 3회 재시도 후 `wizard.rendered` 정상 전송
// - `replay: true`일 때 `wizard.rendered` / `wizard.step` 미전송 및 완료 시 `wizard.close`만 호출
// - `replayNonce` 변경 시 동일 `initialStep={0}`이어도 첫 카드로 복귀
// - 닫기/완료 시 `wizard.close` 중복 호출 0건
import { fireEvent } from '@testing-library/svelte';
import { expect, test, vi } from 'vitest';
import { createFakeClient } from '@screen-ink/client/fake';
import OnboardingWizard from '../lib/screens/OnboardingWizard.svelte';
import { flushClientState, renderWithClient } from './helpers.js';

async function flushRafAndTimers() {
  await flushClientState();
  await new Promise((r) => setTimeout(r, 30));
  await flushClientState();
}

test('최초 실행 마운트 시 wizard.rendered를 정확히 1회 전송한다', async () => {
  const client = createFakeClient();
  const runSpy = vi.spyOn(client, 'run');

  renderWithClient(OnboardingWizard, {
    client,
    props: { initialStep: 0, replay: false, replayNonce: 0 },
  });

  await flushRafAndTimers();
  const renderedCalls = runSpy.mock.calls.filter(([action]) => action === 'wizard.rendered');
  expect(renderedCalls).toHaveLength(1);
});

test('getState 초기 일시 실패 후 백오프 재시도로 복구하고 wizard.rendered를 1회 전송한다', async () => {
  const client = createFakeClient();
  const realGetState = client.getState.bind(client);
  let attempts = 0;
  client.getState = async () => {
    attempts += 1;
    if (attempts <= 2) {
      throw new Error(`transient ipc fail #${attempts}`);
    }
    return realGetState();
  };
  const runSpy = vi.spyOn(client, 'run');

  renderWithClient(OnboardingWizard, {
    client,
    props: { initialStep: 0, replay: false, replayNonce: 0 },
  });

  await new Promise((r) => setTimeout(r, 550));
  await flushClientState();
  expect(attempts).toBe(3);
  const renderedCalls = runSpy.mock.calls.filter(([action]) => action === 'wizard.rendered');
  expect(renderedCalls).toHaveLength(1);
});

test('replay=true일 때는 wizard.rendered와 wizard.step을 전송하지 않고 완료 시 wizard.close만 호출한다', async () => {
  const client = createFakeClient();
  const runSpy = vi.spyOn(client, 'run');

  const { container } = renderWithClient(OnboardingWizard, {
    client,
    props: { initialStep: 4, replay: true, replayNonce: 1 },
  });
  await flushRafAndTimers();

  const nextBtn = container.querySelector('.wiz-footer .wiz-btn.is-primary');
  expect(nextBtn).toBeTruthy();
  await fireEvent.click(nextBtn);
  await flushClientState();

  expect(runSpy.mock.calls.filter(([action]) => action === 'wizard.rendered')).toHaveLength(0);
  expect(runSpy.mock.calls.filter(([action]) => action === 'wizard.step')).toHaveLength(0);

  const finishBtn = container.querySelector('.wiz-footer .wiz-btn.is-primary');
  expect(finishBtn).toBeTruthy();
  await fireEvent.click(finishBtn);
  await flushClientState();

  expect(runSpy.mock.calls.filter(([action]) => action === 'wizard.complete')).toHaveLength(0);
  expect(runSpy.mock.calls.filter(([action]) => action === 'wizard.close')).toHaveLength(1);
});

test('동일 initialStep(0)이더라도 replayNonce가 바뀌면 1번 카드로 되돌아가고 close 중복 호출이 없다', async () => {
  const client = createFakeClient();
  const onClose = vi.fn();
  const runSpy = vi.spyOn(client, 'run');

  const { container, rerender } = renderWithClient(OnboardingWizard, {
    client,
    props: { initialStep: 0, replay: false, replayNonce: 0, onClose },
  });
  await flushRafAndTimers();

  const nextBtn = container.querySelector('.wiz-footer .wiz-btn.is-primary');
  expect(nextBtn).toBeTruthy();
  await fireEvent.click(nextBtn);
  await flushClientState();

  await rerender({ client, initialStep: 0, replay: true, replayNonce: 1, onClose });
  await flushClientState();
  expect(container.querySelector('.wiz-shell')?.getAttribute('data-step')).toBe('welcome');

  const closeBtn = container.querySelector('.wiz-close-btn');
  expect(closeBtn).toBeTruthy();
  await fireEvent.click(closeBtn);
  await flushClientState();

  expect(runSpy.mock.calls.filter(([action]) => action === 'wizard.close')).toHaveLength(1);
  expect(onClose).toHaveBeenCalledTimes(1);
});
