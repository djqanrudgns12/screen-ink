// 우측 하단 캡처 완료 프리뷰 카드(시안 C 최종) 상태·문구·버튼·타이머 순수 모델
import { translate } from '../i18n/core.js';
import { shortenPath } from './template.js';
import { formatComboReadable } from './shortcutDisplay.js';

export const TOAST_DURATION_MS = Object.freeze({
  off: 0,
  '3s': 3000,
  '5s': 5000,
  '10s': 10000,
  '15s': 15000,
  stay: null,
});

export const TOAST_MORPH_MS = 2500;
export const TOAST_LEAVE_GRACE_MS = 1500;
export const TOAST_EXIT_MS = 160;
export const TOAST_PAD = Object.freeze({ top: 28, right: 32, bottom: 48, left: 32 });

/**
 * Rust `ink_domain::recording::size_label`과 동일한 단위로 파일 크기를 포맷한다.
 * @param {number | null | undefined} bytes
 * @returns {string}
 */
export function formatFileBytes(bytes) {
  if (typeof bytes !== 'number' || !Number.isFinite(bytes) || bytes < 0) return '';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1_048_576) return `${(bytes / 1024).toFixed(1)} KB`;
  const mb = bytes / 1_048_576;
  if (mb >= 1024) return `${(mb / 1024).toFixed(1)} GB`;
  if (mb >= 10) return `${Math.round(mb)} MB`;
  return `${mb.toFixed(1)} MB`;
}

/**
 * 토스트 유지 시간(ms). `stay`면 `null`(직접 닫기), `morphed`면 2500ms, `off`/없음이면 0.
 * @param {{ duration?: string, morphed?: boolean } | null | undefined} event
 * @returns {number | null}
 */
export function resolveToastDurationMs(event) {
  if (!event || event.duration === 'off') return 0;
  if (event.duration === 'stay') return null;
  if (event.morphed) return TOAST_MORPH_MS;
  return TOAST_DURATION_MS[event.duration ?? '5s'] ?? 5000;
}

/**
 * 호버·다이얼로그 해제 뒤 남은 시간 계산: `stay`면 null, 유한 시간이면 최소 1500ms 보장.
 * @param {number | null} remainingMs
 * @param {number | null} durationMs
 * @returns {number | null}
 */
export function computeResumeMs(remainingMs, durationMs) {
  if (durationMs === null || remainingMs === null) return null;
  return Math.max(remainingMs, TOAST_LEAVE_GRACE_MS);
}

/**
 * Rust/Fake `CaptureToastEvent`를 시안 C 최종 4상태 뷰 모델로 변환한다.
 * @param {import('@screen-ink/client').CaptureToastEvent | null | undefined} event
 * @param {{ lang?: string, os?: 'windows' | 'macos' | 'win' | 'mac' | string }} [opts]
 */
export function buildCaptureToastView(event, { lang = 'ko', os = 'windows' } = {}) {
  if (!event) return null;
  const tr = (key, params) => translate(lang, key, params, os);
  const kind = event.kind ?? 'copy';
  const morphed = Boolean(event.morphed);
  const durationMs = resolveToastDurationMs(event);
  const isStay = event.duration === 'stay';

  const title =
    kind === 'copy'
      ? tr('captureToast.title.copied')
      : kind === 'unsaved'
        ? tr('captureToast.title.unsaved')
        : kind === 'save'
          ? tr(event.fellBackPictures ? 'captureToast.title.savedPictures' : 'captureToast.title.saved')
          : tr('captureToast.title.both');

  const shortFolder = event.fellBackPictures
    ? tr('captureToast.sub.pictures')
    : event.targetFolder
      ? shortenPath(event.targetFolder, morphed || kind === 'both' ? 18 : 22)
      : tr('captureToast.sub.pictures');

  let subLead = '';
  let subTarget = '';
  let subTargetTitle = '';

  if ((kind === 'copy' || kind === 'unsaved') && !morphed) {
    subLead = tr('captureToast.sub.askSave');
    subTarget = shortFolder;
    subTargetTitle = event.targetFolder || shortFolder;
  } else if (kind === 'save' && !morphed) {
    subLead = tr('captureToast.sub.askCopy');
    subTarget = event.savedName || shortFolder;
    subTargetTitle = event.savedPath || event.targetFolder || subTarget;
  } else {
    subLead = event.savedName || '';
    subTarget = shortFolder;
    subTargetTitle = event.savedPath || event.targetFolder || shortFolder;
  }

  const revealAction = {
    label: tr('captureToast.action.reveal'),
    action: 'capture.openLastSaved',
  };

  /** @type {{ label: string, action: string, tone: 'amber' | 'light' }} */
  let primary;
  /** @type {{ label: string, action: string } | null} */
  let secondary = null;

  if (morphed) {
    primary = { ...revealAction, tone: 'light' };
  } else if (kind === 'copy' || kind === 'unsaved') {
    primary = { label: tr('captureToast.action.save'), action: 'capture.saveLast', tone: 'amber' };
    secondary = { label: tr('captureToast.action.saveAs'), action: 'capture.saveLastAs' };
  } else if (kind === 'save') {
    primary = { label: tr('captureToast.action.copy'), action: 'capture.copyLast', tone: 'amber' };
    secondary = revealAction;
  } else {
    primary = { ...revealAction, tone: 'light' };
    secondary = { label: tr('captureToast.action.saveAs'), action: 'capture.saveLastAs' };
  }

  const drawTitleBase = tr('captureToast.action.draw');
  const drawReadable = event.drawKey ? formatComboReadable(event.drawKey, os) : '';
  const drawAction = event.canDraw
    ? {
        action: 'capture.toDraw',
        title: drawReadable ? `${drawTitleBase} · ${drawReadable}` : drawTitleBase,
        ariaLabel: drawTitleBase,
      }
    : null;

  const hexChip = event.hex
    ? { label: event.hex, action: 'capture.copyHex' }
    : null;

  const format = event.format === 'jpg' || event.format === 'webp' ? event.format : 'png';
  const quality = event.quality === 'sharp' || event.quality === 'compact' ? event.quality : 'balanced';
  const scaleMode = ['logical1x', 'half', 'max1920'].includes(String(event.scaleMode)) ? event.scaleMode : 'native';
  const defaultOpts = { format, quality, scaleMode };
  const canScale1x = Boolean(event.canScale1x);
  const showFormatSplit = !morphed && (kind === 'copy' || kind === 'unsaved');
  const savedBytes = typeof event.savedBytes === 'number' && event.savedBytes > 0 ? event.savedBytes : null;
  const savedSizeLabel = kind !== 'copy' && savedBytes ? formatFileBytes(savedBytes) : '';
  const savedFormatTag = kind !== 'copy' ? format.toUpperCase() : '';

  return {
    id: event.id,
    kind,
    morphed,
    sizeLabel: `${event.width}×${event.height}`,
    savedSizeLabel,
    savedFormatTag,
    showFormatSplit,
    defaultOpts,
    canScale1x,
    thumbUrl: event.thumbUrl || '',
    hexChip,
    title,
    subLead,
    subTarget,
    subTargetTitle,
    occludedNote: event.occludedIncluded ? tr('captureToast.sub.occluded') : '',
    primary,
    secondary,
    drawAction,
    dismissAria: tr('captureToast.action.dismiss'),
    ariaLabel: tr('captureToast.aria'),
    durationMs,
    isStay,
    showProgress: durationMs !== null && durationMs > 0,
  };
}
