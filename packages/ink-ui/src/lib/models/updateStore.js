/**
 * Microsoft Store 판 업데이트 도크의 화면 모델.
 *
 * Store 판은 앱이 직접 내려받지 않고 Store가 내려받아 설치한다. 스냅숏에는 노트·용량·릴리스 주소가 없고
 * 새 판 번호도 모를 수 있다('—'). 그래서 도크의 같은 칸(왼쪽 무대·머리·본문·하단 단추)을 Store에 맞는
 * 내용으로 채운다. 단추는 늘 두 개다. 기본은 [지금 업데이트]가 강조되고, 실패하면 [Store 열기]가 강조된다.
 */

/** Store API를 쓸 수 없을 때(설치 불가 안내만 보이는 제안) 쓰는 제안 ID. */
export const STORE_UNAVAILABLE_OFFER = 'store:unavailable';

/**
 * 판 번호를 화면에 쓸 수 있는지. Store는 판을 모르면 '—'를 보낸다.
 * @param {unknown} version
 * @returns {string} 쓸 수 있는 판 번호, 모르면 빈 문자열
 */
export function knownVersion(version) {
  const v = typeof version === 'string' ? version.trim().replace(/^[vV]/, '') : '';
  return /\d/.test(v) ? v : '';
}

/**
 * 핀·녹화·판서가 켜져 있으면 설치 중 앱이 다시 시작될 때 작업이 끊기므로 설치를 막는다.
 * @param {any} appState
 */
export function isStoreInstallBlocked(appState) {
  if (!appState) return false;
  const rec = appState.recording;
  return (
    Number(appState.pins ?? 0) > 0 ||
    Boolean(rec?.active) ||
    ['starting', 'recording', 'finalizing'].includes(rec?.phase) ||
    appState.mode?.mode === 'draw'
  );
}

/**
 * @typedef {'available' | 'installing' | 'done' | 'failed'} StorePhase
 * @typedef {'install' | 'retry' | 'openStore' | 'installing' | 'confirm' | 'close'} StoreActionId
 * @typedef {{ id: StoreActionId, tone: 'ghost' | 'primary' | 'ok', disabled: boolean, enter?: boolean }} StoreAction
 */

/**
 * @param {{
 *   status?: string,
 *   offerId?: string,
 *   percent?: number,
 *   appState?: any,
 *   rejected?: boolean,
 * }} input
 *   - `appState`: 앱 상태를 아직 못 읽었으면 null(설치를 막는다).
 *   - `rejected`: 이번 제안에 보낸 설치 요청이 거절됐다(앱이 Store를 부르지 못함).
 */
export function storeDockView({ status = 'available', offerId = '', percent = 0, appState = null, rejected = false }) {
  /** @type {StorePhase} */
  const phase =
    status === 'applying' ? 'installing' : status === 'ready' ? 'done' : status === 'error' || rejected ? 'failed' : 'available';
  const unavailable = offerId === STORE_UNAVAILABLE_OFFER;
  const busy = isStoreInstallBlocked(appState);
  const canInstall = Boolean(appState) && !busy && !unavailable && (phase === 'available' || phase === 'failed');
  const pct = Math.max(0, Math.min(100, Math.round(Number(percent) || 0)));

  /** @type {StoreAction[]} */
  let actions;
  switch (phase) {
    case 'installing':
      actions = [
        { id: 'openStore', tone: 'ghost', disabled: false },
        { id: 'installing', tone: 'primary', disabled: true },
      ];
      break;
    case 'done':
      actions = [
        { id: 'openStore', tone: 'ghost', disabled: false },
        { id: 'confirm', tone: 'ok', disabled: false, enter: true },
      ];
      break;
    case 'failed':
      actions = [
        unavailable
          ? { id: 'close', tone: 'ghost', disabled: false }
          : { id: 'retry', tone: 'ghost', disabled: !canInstall },
        { id: 'openStore', tone: 'primary', disabled: false, enter: true },
      ];
      break;
    default:
      actions = [
        { id: 'openStore', tone: 'ghost', disabled: false },
        { id: 'install', tone: 'primary', disabled: !canInstall, enter: true },
      ];
  }

  return {
    phase,
    busy,
    unavailable,
    canInstall,
    percent: phase === 'done' ? 100 : pct,
    /** 설치 중인데 진행률을 아직 모른다(막대를 맥박으로 그린다). */
    indeterminate: phase === 'installing' && pct === 0,
    actions,
  };
}
