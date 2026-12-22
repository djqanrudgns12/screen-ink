// 이동형 업데이트 팝업 순수 뷰모델 — 정규화·릴리스 노트 정리·단위 포맷·단계/탭 상태 판정.

const MAX_HIGHLIGHTS = 2;
const MAX_CHANGES = 3;
const MAX_TOTAL_NOTES = 5;
const MAX_MODAL_ITEMS = 3;
const VALID_NOTE_CATEGORIES = new Set(['feature', 'polish', 'speed', 'fix']);

const VALID_STATUSES = new Set(['available', 'downloading', 'verifying', 'ready', 'applying', 'error']);
const VALID_STEP_STATES = new Set(['done', 'active', 'wait', 'error']);

const CHANNEL_PROFILES = Object.freeze({
  'win-exe': {
    channel: 'win-exe',
    verifyKey: 'updateUi.popup.verify.winExe',
    verifyMetaKey: 'updateUi.popup.verifyMeta.match',
    relaunchKey: 'updateUi.popup.relaunch.winExe',
    applyStepKey: 'updateUi.popup.stepApply',
  },
  'win-portable': {
    channel: 'win-portable',
    verifyKey: 'updateUi.popup.verify.winExe',
    verifyMetaKey: 'updateUi.popup.verifyMeta.match',
    relaunchKey: 'updateUi.popup.relaunch.winUnpackaged',
    applyStepKey: 'updateUi.popup.stepApplyReveal',
  },
  'win-msix': {
    channel: 'win-msix',
    verifyKey: 'updateUi.popup.verify.winMsix',
    verifyMetaKey: 'updateUi.popup.verifyMeta.trusted',
    relaunchKey: 'updateUi.popup.relaunch.winMsix',
    applyStepKey: 'updateUi.popup.stepApply',
  },
  'win-unpackaged': {
    channel: 'win-unpackaged',
    verifyKey: 'updateUi.popup.verify.winUnpackaged',
    verifyMetaKey: 'updateUi.popup.verifyMeta.trusted',
    relaunchKey: 'updateUi.popup.relaunch.winUnpackaged',
    applyStepKey: 'updateUi.popup.stepApplyReveal',
  },
  'mac-app': {
    channel: 'mac-app',
    verifyKey: 'updateUi.popup.verify.macApp',
    verifyMetaKey: 'updateUi.popup.verifyMeta.keepPerm',
    relaunchKey: 'updateUi.popup.relaunch.macApp',
    applyStepKey: 'updateUi.popup.stepApply',
  },
});

const GENERIC_PROFILE = Object.freeze({
  channel: 'generic',
  verifyKey: 'updateUi.popup.verify.generic',
  verifyMetaKey: 'updateUi.popup.verifyMeta.trusted',
  relaunchKey: 'updateUi.popup.relaunch.generic',
  applyStepKey: 'updateUi.popup.stepApply',
});

/**
 * 2자리 0-패딩 번호('01'..'05').
 * @param {number} n
 * @returns {string}
 */
function padTwo(n) {
  return String(n).padStart(2, '0');
}

/**
 * 레거시 1줄 릴리스 문구(`제목: 설명` 또는 `[cat] 제목 — 설명`)를 카테고리·제목·설명 항목으로 분리한다.
 * @param {string} text
 * @param {number} idx
 * @returns {{ category: 'feature'|'polish'|'speed'|'fix', title: string, summary: string }}
 */
export function parseNoteLineToItem(text, idx = 0) {
  let raw = String(text ?? '').trim().replace(/^\[!\]\s*|^!\s*/, '');
  /** @type {'feature'|'polish'|'speed'|'fix' | null} */
  let explicitCat = null;
  const tagMatch = raw.match(/^\[(feature|polish|speed|fix)\]\s*(.+)$/i);
  if (tagMatch) {
    explicitCat = /** @type {'feature'|'polish'|'speed'|'fix'} */ (tagMatch[1].toLowerCase());
    raw = tagMatch[2].trim();
  }

  let title = '';
  let summary = '';
  const dashIdx = raw.indexOf(' — ');
  const colonIdx = raw.indexOf(':');
  if (dashIdx > 0 && dashIdx < 24) {
    title = raw.slice(0, dashIdx).trim();
    summary = raw.slice(dashIdx + 3).trim();
  } else if (colonIdx > 0 && colonIdx < 24) {
    title = raw.slice(0, colonIdx).trim();
    summary = raw.slice(colonIdx + 1).trim();
  } else {
    title = raw;
    summary = '';
  }

  let category = explicitCat;
  if (!category) {
    category = idx < 2 ? 'feature' : 'polish';
    if (/고쳤|해결|복구|멈춤|오류|수정|바꿨|안정|fix|crash|freeze|prevent|replaces/i.test(raw)) {
      category = 'fix';
    } else if (/빨라|속도|지연|단축|가속|fast|speed|quicker|latency/i.test(raw)) {
      category = 'speed';
    } else if (/다듬|바뀌|개선|글자|크기|ui|design|edit|resize|polish/i.test(raw)) {
      category = 'polish';
    }
  }
  return { category, title, summary };
}

/**
 * 문자열 배열 또는 `{ highlights, changes, items?, totalCount? }` 구조체 릴리스 노트를 정리한다.
 * - `highlights`/`changes`: 최대 5건(기존 하위 호환 계약 유지).
 * - `items` / `displayItems`: 구조화 3~5건과 모달 노출용 상위 3건.
 * @param {unknown} raw
 * @returns {{
 *   highlights: Array<{ num: string, text: string }>,
 *   changes: Array<{ num: string, text: string }>,
 *   total: number,
 *   items: Array<{ category: 'feature'|'polish'|'speed'|'fix', title: string, summary: string }>,
 *   displayItems: Array<{ category: 'feature'|'polish'|'speed'|'fix', title: string, summary: string }>,
 *   totalCount: number,
 * }}
 */
export function normalizeReleaseNotes(raw) {
  /** @type {string[]} */
  let hi = [];
  /** @type {string[]} */
  let ch = [];
  /** @type {Array<{ category: 'feature'|'polish'|'speed'|'fix', title: string, summary: string }>} */
  let structuredItems = [];
  let explicitTotal = 0;

  if (Array.isArray(raw)) {
    const clean = raw.map((item) => String(item ?? '').trim()).filter(Boolean);
    const hasExplicitMarker = clean.some((s) => s.startsWith('!') || s.startsWith('[!]'));
    if (hasExplicitMarker) {
      for (const s of clean) {
        if (s.startsWith('[!]')) hi.push(s.slice(3).trim());
        else if (s.startsWith('!')) hi.push(s.slice(1).trim());
        else ch.push(s);
      }
      hi = hi.filter(Boolean);
      ch = ch.filter(Boolean);
    } else if (clean.length <= 2) {
      hi = clean;
    } else {
      hi = clean.slice(0, MAX_HIGHLIGHTS);
      ch = clean.slice(MAX_HIGHLIGHTS);
    }
  } else if (raw && typeof raw === 'object') {
    const obj = /** @type {{ highlights?: unknown, changes?: unknown, items?: unknown, totalCount?: unknown }} */ (raw);
    hi = Array.isArray(obj.highlights)
      ? obj.highlights.map((item) => String(item ?? '').trim()).filter(Boolean)
      : [];
    ch = Array.isArray(obj.changes)
      ? obj.changes.map((item) => String(item ?? '').trim()).filter(Boolean)
      : [];
    if (Array.isArray(obj.items)) {
      structuredItems = obj.items
        .map((it) => {
          if (!it || typeof it !== 'object') return null;
          const rawCat = String(it.category ?? '').trim().toLowerCase();
          const category = VALID_NOTE_CATEGORIES.has(rawCat)
            ? /** @type {'feature'|'polish'|'speed'|'fix'} */ (rawCat)
            : 'polish';
          const title = String(it.title ?? '').trim();
          const summary = String(it.summary ?? '').trim();
          if (!title && !summary) return null;
          return { category, title, summary };
        })
        .filter(Boolean)
        .slice(0, MAX_TOTAL_NOTES);
    }
    const rawCount = Number(obj.totalCount ?? 0);
    if (Number.isFinite(rawCount) && rawCount > 0) {
      explicitTotal = Math.floor(rawCount);
    }
  }

  const hiCapped = hi.slice(0, MAX_HIGHLIGHTS);
  const remaining = Math.max(0, MAX_TOTAL_NOTES - hiCapped.length);
  const chCapped = ch.slice(0, Math.min(MAX_CHANGES, remaining));

  let seq = 1;
  const highlights = hiCapped.map((text) => ({ num: padTwo(seq++), text }));
  const changes = chCapped.map((text) => ({ num: padTwo(seq++), text }));
  const total = highlights.length + changes.length;

  const items =
    structuredItems.length > 0
      ? structuredItems
      : [...hiCapped, ...chCapped].map((line, i) => parseNoteLineToItem(line, i));
  const displayItems = items.slice(0, MAX_MODAL_ITEMS);
  const totalCount = Math.max(items.length, total, explicitTotal);

  return { highlights, changes, total, items, displayItems, totalCount };
}

/**
 * ISO/점 표기 날짜 문자열을 `'YYYY.MM.DD'` 표기로 맞춘다.
 * @param {unknown} raw
 * @returns {string}
 */
export function formatReleaseDate(raw) {
  if (typeof raw !== 'string') return '';
  const trimmed = raw.trim();
  if (!trimmed) return '';
  const m = trimmed.match(/^(\d{4})[-./](\d{1,2})[-./](\d{1,2})/);
  if (!m) return '';
  return `${m[1]}.${m[2].padStart(2, '0')}.${m[3].padStart(2, '0')}`;
}

/**
 * 바이트 크기를 UI 표시용 문자열(`7.4 MB`, `512 KB`)로 바꾼다. 0 이하/비유효 값은 빈 문자열.
 * @param {unknown} bytes
 * @returns {string}
 */
export function formatBytes(bytes) {
  const n = Number(bytes);
  if (!Number.isFinite(n) || n <= 0) return '';
  if (n < 1024) return `${Math.round(n)} B`;
  const kb = n / 1024;
  if (kb < 1024) return `${kb >= 100 ? Math.round(kb) : kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  const gb = mb / 1024;
  return `${gb.toFixed(2)} GB`;
}

/**
 * 초당 바이트 속도를 `3.4 MB/s` 형태로 바꾼다.
 * @param {unknown} bytesPerSec
 * @returns {string}
 */
export function formatSpeed(bytesPerSec) {
  const formatted = formatBytes(bytesPerSec);
  return formatted ? `${formatted}/s` : '';
}

/**
 * 남은 시간(초)을 번역 문자열로 바꾼다.
 * @param {unknown} etaSeconds
 * @param {(key: string, vars?: Record<string, any>) => string} tr
 * @returns {string}
 */
export function formatEta(etaSeconds, tr) {
  const sec = Number(etaSeconds);
  if (!Number.isFinite(sec) || sec <= 0) return '';
  if (sec < 60) return tr('updateUi.popup.etaSeconds', { s: Math.max(1, Math.round(sec)) });
  return tr('updateUi.popup.etaMinutes', { m: Math.max(1, Math.round(sec / 60)) });
}

/**
 * 배포 채널별 문구 키 묶음을 돌려준다.
 * @param {unknown} channel
 */
export function resolveChannelProfile(channel) {
  if (typeof channel === 'string' && channel in CHANNEL_PROFILES) {
    return CHANNEL_PROFILES[/** @type {keyof typeof CHANNEL_PROFILES} */ (channel)];
  }
  return GENERIC_PROFILE;
}

/**
 * 업데이트 상태와 서버 steps를 바탕으로 4단계 파이프라인 상태를 결정한다.
 * @param {{ status?: string, steps?: Record<string, any> | null, progress?: { percent?: number } | null }} state
 * @returns {{ feed: 'done'|'active'|'wait'|'error', download: 'done'|'active'|'wait'|'error', verify: 'done'|'active'|'wait'|'error', apply: 'done'|'active'|'wait'|'error' }}
 */
export function resolveStepStates(state) {
  const rawSteps = state?.steps;
  if (
    rawSteps &&
    typeof rawSteps === 'object' &&
    VALID_STEP_STATES.has(rawSteps.feed) &&
    VALID_STEP_STATES.has(rawSteps.download) &&
    VALID_STEP_STATES.has(rawSteps.verify) &&
    VALID_STEP_STATES.has(rawSteps.apply)
  ) {
    return {
      feed: rawSteps.feed,
      download: rawSteps.download,
      verify: rawSteps.verify,
      apply: rawSteps.apply,
    };
  }

  switch (state?.status) {
    case 'downloading':
      return { feed: 'done', download: 'active', verify: 'wait', apply: 'wait' };
    case 'verifying':
      return { feed: 'done', download: 'done', verify: 'active', apply: 'wait' };
    case 'ready':
      return { feed: 'done', download: 'done', verify: 'done', apply: 'wait' };
    case 'applying':
      return { feed: 'done', download: 'done', verify: 'done', apply: 'active' };
    case 'error': {
      const pct = Number(state?.progress?.percent ?? 0);
      if (pct >= 100) {
        return { feed: 'done', download: 'done', verify: 'error', apply: 'wait' };
      }
      return { feed: 'done', download: 'error', verify: 'wait', apply: 'wait' };
    }
    case 'available':
    default:
      return { feed: 'done', download: 'wait', verify: 'wait', apply: 'wait' };
  }
}

/**
 * 버전 문자열 앞의 불필요한 `v`/`V`를 제거한다.
 * @param {unknown} v
 * @returns {string}
 */
export function stripVersionPrefix(v) {
  if (typeof v !== 'string') return '';
  return v.trim().replace(/^[vV]/, '');
}

/**
 * 외부(IPC / fake)에서 받은 UpdateState를 안전하게 정규화한다.
 * @param {any} raw
 */
export function normalizeUpdateState(raw) {
  const src = raw && typeof raw === 'object' ? raw : {};
  const status = VALID_STATUSES.has(src.status) ? src.status : 'available';
  const rawChannel = src.channel === 'mac' ? 'mac-app' : src.channel;
  const channel =
    typeof rawChannel === 'string' && rawChannel in CHANNEL_PROFILES ? rawChannel : 'win-exe';
  const rawPct = Number(src.progress?.percent ?? (status === 'ready' || status === 'applying' ? 100 : 0));
  const percent = Number.isFinite(rawPct) ? Math.max(0, Math.min(100, Math.round(rawPct))) : 0;
  const totalBytes = Math.max(0, Number(src.progress?.totalBytes ?? src.sizeBytes ?? 0) || 0);
  const downloadedBytes = Math.max(0, Number(src.progress?.downloadedBytes ?? 0) || 0);
  const speedBytesPerSec = Math.max(0, Number(src.progress?.speedBytesPerSec ?? 0) || 0);
  const etaSecondsRaw = src.progress?.etaSeconds;
  const etaSeconds =
    etaSecondsRaw != null && Number.isFinite(Number(etaSecondsRaw)) && Number(etaSecondsRaw) > 0
      ? Math.round(Number(etaSecondsRaw))
      : null;

  const sizeBytes = Math.max(0, Number(src.sizeBytes ?? totalBytes) || 0);
  const signatureState =
    src.signatureState === 'verified' || src.signatureState === 'failed' || src.signatureState === 'trusted'
      ? src.signatureState
      : status === 'error'
        ? 'failed'
        : status === 'ready' || status === 'applying'
          ? 'verified'
          : 'trusted';

  const progress = {
    percent,
    downloadedBytes,
    totalBytes,
    speedBytesPerSec,
    etaSeconds,
  };

  const revisionRaw = Number(src.revision ?? 0);
  const revision = Number.isFinite(revisionRaw) && revisionRaw > 0 ? Math.floor(revisionRaw) : 0;
  const offerId = typeof src.offerId === 'string' ? src.offerId : '';
  const actionKind =
    src.actionKind === 'openRelease' || src.actionKind === 'downloadPortable' || src.actionKind === 'install'
      ? src.actionKind
      : channel === 'win-portable'
        ? 'downloadPortable'
        : 'install';

  return {
    revision,
    offerId,
    actionKind,
    status,
    channel,
    currentVersion: stripVersionPrefix(src.currentVersion) || '2.1.10',
    nextVersion: stripVersionPrefix(src.nextVersion) || '2.1.10',
    releaseDate: formatReleaseDate(src.releaseDate),
    sizeBytes,
    signatureState,
    releaseUrl: typeof src.releaseUrl === 'string' ? src.releaseUrl.trim() : '',
    notes: normalizeReleaseNotes(src.notes),
    progress,
    steps: resolveStepStates({ status, steps: src.steps, progress }),
    error:
      src.error && typeof src.error === 'object'
        ? {
            step: typeof src.error.step === 'string' ? src.error.step : 'download',
            message: typeof src.error.message === 'string' ? src.error.message : '',
          }
        : null,
  };
}

/**
 * 상태가 대기(`available`)에서 진행·완료·오류로 넘어갈 때만 진행 상태 탭으로 자동 전환한다.
 * 다운로드 진행 중 사용자가 직접 `릴리스 노트` 탭을 클릭했을 때는 강제로 되돌리지 않는다.
 * @param {string | null | undefined} prevStatus
 * @param {string} nextStatus
 * @returns {boolean}
 */
export function shouldAutoSwitchToStatus(prevStatus, nextStatus) {
  const isActive =
    nextStatus === 'downloading' ||
    nextStatus === 'verifying' ||
    nextStatus === 'ready' ||
    nextStatus === 'applying' ||
    nextStatus === 'error';
  if (!isActive) return false;
  return !prevStatus || prevStatus === 'available';
}

/**
 * 스냅숏 또는 `{ revision, snapshot }` 봉투에서 리비전과 실제 스냅숏을 꺼낸다 (`B-15`).
 * @param {any} raw
 * @returns {{ revision: number, snapshot: any | null }}
 */
export function extractUpdateEnvelope(raw) {
  if (!raw || typeof raw !== 'object') {
    return { revision: 0, snapshot: null };
  }
  if (Object.prototype.hasOwnProperty.call(raw, 'snapshot')) {
    const revRaw = Number(raw.revision ?? 0);
    const revision = Number.isFinite(revRaw) && revRaw > 0 ? Math.floor(revRaw) : 0;
    const snapshot = raw.snapshot && typeof raw.snapshot === 'object' ? raw.snapshot : null;
    return { revision, snapshot };
  }
  const revRaw = Number(raw.revision ?? 0);
  const revision = Number.isFinite(revRaw) && revRaw > 0 ? Math.floor(revRaw) : 0;
  return { revision, snapshot: raw };
}

/**
 * 직전까지 수락한 최대 리비전(`lastRevision`)을 기준으로 봉투/스냅숏 수락 여부를 판정한다 (`B-15`, `P1 #12`).
 * 철회(`{ revision: 7, snapshot: null }`) 뒤에 도착한 구 리비전 초기 조회(`{ revision: 5, snapshot: {...} }`)를 차단한다.
 * @param {number} lastRevision
 * @param {any} incomingRaw
 * @returns {{ accept: boolean, revision: number, snapshot: any | null }}
 */
export function resolveIncomingUpdate(lastRevision, incomingRaw) {
  const { revision, snapshot } = extractUpdateEnvelope(incomingRaw);
  const curRev = Number.isFinite(Number(lastRevision)) && Number(lastRevision) > 0 ? Math.floor(Number(lastRevision)) : 0;
  if (curRev > 0 && revision > 0 && revision < curRev) {
    return { accept: false, revision: curRev, snapshot };
  }
  const nextRevision = revision > 0 ? Math.max(curRev, revision) : curRev;
  return { accept: true, revision: nextRevision, snapshot };
}

/**
 * 스냅숏 `revision` 단조 증가 역전 방지 검사 (`B-15`).
 * @param {any} current
 * @param {any} incoming
 * @returns {boolean}
 */
export function shouldAcceptSnapshot(current, incoming) {
  const curRev = typeof current === 'number' ? current : Number(current?.revision ?? 0);
  return resolveIncomingUpdate(curRev, incoming).accept;
}

/**
 * 오류 안내 문구를 화면 언어로 변환한다. 번역 키(`update.error.*` / `update.fetch.*`)가 전달되면
 * `tr(msg)`로 치환하고, 비어 있으면 기본 오류 문구를 돌려준다.
 * @param {{ message?: string } | null | undefined} error
 * @param {(key: string, vars?: Record<string, any>) => string} tr
 * @returns {string}
 */
export function resolveUpdateErrorText(error, tr) {
  const msg = typeof error?.message === 'string' ? error.message.trim() : '';
  if (!msg) return tr('updateUi.popup.subErrorFallback');
  if (msg.startsWith('update.error.') || msg.startsWith('update.fetch.')) {
    return tr(msg);
  }
  return msg;
}

/** 오류 직후 재시도 연타를 막는 최소 대기 시간(ms). */
export const RETRY_COOLDOWN_MS = 1500;

/**
 * 같은 제안(`offerId`)에서 연속으로 발생한 다운로드 오류 횟수를 추적한다.
 * 동일 리비전 재수신은 중복 집계하지 않고, 다른 제안이나 대기·준비 완료로 넘어가면 초기화한다.
 * @param {{ offerId: string, lastRevision: number, count: number } | null | undefined} prev
 * @param {{ offerId?: string, revision?: number, status?: string, error?: { step?: string } | null, steps?: { download?: string } | null } | null | undefined} nextNorm
 * @returns {{ offerId: string, lastRevision: number, count: number }}
 */
export function trackDownloadFailureCount(prev, nextNorm) {
  const offerId = typeof nextNorm?.offerId === 'string' ? nextNorm.offerId : '';
  const revRaw = Number(nextNorm?.revision ?? 0);
  const rev = Number.isFinite(revRaw) && revRaw > 0 ? Math.floor(revRaw) : 0;
  if (!nextNorm || nextNorm.status === 'available' || nextNorm.status === 'ready') {
    return { offerId, lastRevision: rev, count: 0 };
  }
  const sameOffer = Boolean(prev && prev.offerId === offerId);
  const prevCount = sameOffer ? Math.max(0, Number(prev?.count ?? 0) || 0) : 0;
  const prevRev = sameOffer ? Math.max(0, Number(prev?.lastRevision ?? 0) || 0) : 0;
  const isDownloadError =
    nextNorm.status === 'error' &&
    (nextNorm.error?.step === 'download' || nextNorm.steps?.download === 'error');
  if (!isDownloadError) {
    return { offerId, lastRevision: Math.max(prevRev, rev), count: prevCount };
  }
  if (sameOffer && rev > 0 && rev <= prevRev) {
    return { offerId, lastRevision: prevRev, count: prevCount };
  }
  return { offerId, lastRevision: Math.max(prevRev, rev), count: prevCount + 1 };
}

/**
 * 다운로드 단계 오류가 2회 이상 연속 발생했는지 판정한다(브라우저 직접 내려받기 강조 조건).
 * @param {{ status?: string, error?: { step?: string } | null, steps?: { download?: string } | null } | null | undefined} norm
 * @param {number} downloadFailCount
 * @returns {boolean}
 */
export function shouldEmphasizeManualDownload(norm, downloadFailCount) {
  if (!norm || norm.status !== 'error') return false;
  const isDownloadError = norm.error?.step === 'download' || norm.steps?.download === 'error';
  return isDownloadError && Number(downloadFailCount) >= 2;
}

/**
 * 오류 화면에서 브라우저 직접 내려받기(릴리스 페이지 열기) 버튼을 노출할 수 있는지 판정한다.
 * @param {{ releaseUrl?: string } | null | undefined} norm
 * @param {boolean} hasLiveOffer
 * @returns {boolean}
 */
export function canOfferManualDownload(norm, hasLiveOffer) {
  return Boolean(hasLiveOffer || (typeof norm?.releaseUrl === 'string' && norm.releaseUrl.trim().length > 0));
}

/** 업데이트 창 패널의 설계 크기(논리 px). Rust `UPDATE_WINDOW_W`·`UPDATE_WINDOW_H`와 같다. */
export const UPDATE_PANEL_SIZE = Object.freeze({ width: 548, height: 304 });

/**
 * 창의 보이는 영역이 패널 설계 크기보다 작을 때 패널 전체를 줄여 맞출 비율. 넉넉하면 1.
 * 창은 100% 배율 픽셀로 잡혔는데 화면이 125%로 그려지는 경우(배율이 다른 모니터 이동, 화면 확대)에도
 * 오른쪽 단추나 아래 줄이 잘리지 않게 한다. 반올림으로 생기는 1px 안팎 차이는 무시한다.
 * @param {number} viewW
 * @param {number} viewH
 * @returns {number}
 */
export function updatePanelFitScale(viewW, viewH) {
  const w = Number(viewW);
  const h = Number(viewH);
  if (!(w > 0) || !(h > 0)) return 1;
  const s = Math.min(1, w / UPDATE_PANEL_SIZE.width, h / UPDATE_PANEL_SIZE.height);
  if (s >= 0.995) return 1;
  return Math.max(0.5, Math.floor(s * 1000) / 1000);
}
