export const MAX_BODY_BYTES = 32 * 1024;
export const MAX_BATCH_SIZE = 50;
export const ALLOWED_PATH = '/v1/batch';
export const DEFAULT_INGEST_URL = 'https://us.i.posthog.com/batch/';
export const PROXY_USER_AGENT = 'Shookshok-Telemetry-Proxy/1';
export const UPSTREAM_TIMEOUT_MS = 8500;

// IP 리터럴(. / :)이 distinct_id로 유입되지 않도록 영숫자·밑줄·하이픈만 허용한다.
const DISTINCT_ID_RE = /^[a-zA-Z0-9_-]{8,128}$/;
const ISO_TIMESTAMP_RE =
  /^\d{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12]\d|3[01])T(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d(?:\.\d{1,9})?(?:Z|[+-](?:[01]\d|2[0-3]):[0-5]\d)$/;
// 앱이 이벤트마다 한 번 뽑는 무작위 UUID(v4, 소문자). 업스트림 응답 전에 끊겨 앱이 같은 묶음을 다시 보내도
// PostHog가 같은 uuid를 한 건으로 합치도록 그대로 넘긴다. 형식이 다르면 버리고 PostHog가 새로 매긴다.
const EVENT_UUID_RE = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
// eslint-disable-next-line no-control-regex
const CONTROL_CHAR_RE = /[\u0000-\u001f\u007f]/;
const UTF8_DECODER = new TextDecoder('utf-8', { fatal: false });

export const ALLOWED_COMMON_PROPS = new Set([
  'app_version',
  'os',
  'arch',
  'channel',
  'environment',
  '$session_id',
]);

export const ALLOWED_EVENT_PROPS = Object.freeze({
  app_version_seen: new Set(['prev_version']),
  app_started: new Set(['autostart']),
  session_started: new Set([]),
  app_active: new Set(['prev_active_gap', 'history_origin', 'active_days_7', 'active_days_28', 'history_days', 'install_age_bucket', 'age_milestone']),
  app_alive: new Set(['prev_alive_gap', 'alive_origin', 'alive_days_28', 'history_days']),
  queue_dropped: new Set(['dropped_bucket', 'kind']),
  telemetry_gap: new Set(['days_bucket']),
  active_minute: new Set(['tool_id']),
  tool_active_minute: new Set(['tool_id']),
  app_error: new Set(['area', 'code']),

  capture_started: new Set(['kind', 'source']),
  capture_completed: new Set([
    'kind',
    'output',
    'format',
    'scale_1x',
    'override_used',
    'annotated',
    'mosaic_used',
    'smart_pick',
    'level_moves',
    'magnet_off',
  ]),
  capture_cancelled: new Set(['after_ms_bucket', 'had_annot']),
  capture_restored: new Set([]),
  capture_color_picked: new Set(['action', 'format']),
  capture_quick_completed: new Set(['mode', 'fallback', 'blocked']),
  capture_annot_used: new Set(['tools', 'undo_count', 'style_changed', 'eyedropper_used']),
  capture_toast_action: new Set(['action', 'override_used']),

  record_started: new Set(['target', 'fps', 'quality', 'max_res', 'mic', 'cursor']),
  record_finished: new Set(['duration_bucket', 'stop_reason']),
  record_discarded: new Set([]),
  record_recovered: new Set(['action']),

  draw_session_finished: new Set([
    'source',
    'duration_bucket',
    'strokes_bucket',
    'tools_used',
    'shapes_used',
    'modifier_shape_used',
    'dashed_used',
    'shape_corrected_auto',
    'shape_suggest_accepted',
    'shape_suggest_rejected',
    'eyedropper_used',
    'style_panel_used',
    'zoom_used',
    'clear_used',
    'undo_redo_used',
    'toolbar_toggled',
    'cheatsheet_opened',
    'kept',
    'return_to_zoom',
  ]),
  draw_exported: new Set(['action']),
  draw_restored: new Set(['kind']),

  board_session_finished: new Set([
    'template',
    'picker_opened',
    'switched_templates',
    'pages_count',
    'pinned_default',
    'returned_to_screen',
  ]),

  live_zoom_finished: new Set([
    'duration_bucket',
    'start_scale_bucket',
    'max_scale_bucket',
    'zoom_draw_used',
    'lock_used',
    'cursor_style',
    'minimap_on',
  ]),

  pin_created: new Set(['source', 'kind', 'theme', 'frame']),
  pin_action: new Set(['action']),

  topmost_action: new Set(['action', 'source']),

  timer_window_action: new Set(['action']),
  timer_run_action: new Set(['action', 'mode', 'face', 'layout', 'always_on_top', 'sound_on']),

  hotkeys_paused_toggled: new Set(['enabled']),
  shortcut_changed: new Set(['kind']),
  shortcut_pdf_exported: new Set([]),
  settings_action: new Set(['action', 'setting_key']),
  onboarding_decision: new Set(['reason', 'channel', 'portable', 'readonly', 'autostart_launch']),
  onboarding_state: new Set(['stage']),
  onboarding_step: new Set(['step']),
  ui_surface_opened: new Set(['surface', 'key']),
  update_action: new Set(['action', 'channel', 'update_channel', 'error_code', 'reason', 'waited_bucket']),
  element_placed: new Set(['pack_kind', 'mode']),
  tray_item_clicked: new Set(['item', 'view', 'platform', 'theme', 'hotkeys_enabled']),
});

export const ALLOWED_EVENTS = new Set(Object.keys(ALLOWED_EVENT_PROPS));

// 공식 안내 사이트(shookshok.link) 방문 통계 — 앱과 분리된 사이트 전용 경로.
// 브라우저 sendBeacon은 text/plain 단순 요청이라 CORS 사전 요청(OPTIONS, WAF 차단 대상)이 없다.
// 이 경로는 Origin이 공식 사이트이고 text/plain일 때만 열리며, site_* 이벤트와 아래 속성만 통과시킨다.
// 앱 경로(application/json)는 site_* 이벤트를 받지 않는다.
export const SITE_ORIGINS = new Set(['https://shookshok.link', 'https://www.shookshok.link']);

export const SITE_EVENT_PROPS = Object.freeze({
  site_pageview: new Set(['path', 'referrer_host', 'utm_source', 'utm_medium', 'utm_campaign', 'device']),
  site_download_click: new Set(['path', 'target', 'placement', 'device']),
});

export const SITE_EVENTS = new Set(Object.keys(SITE_EVENT_PROPS));

// 사이트 속성 값은 문자·숫자·/_.:+- 만(공백·@·?·&·= 불가) 받아 이메일·쿼리 문자열 같은 자유 입력이 들어오지 않게 한다.
const SITE_VALUE_RE = /^[\p{L}\p{N}/_.:+-]{1,64}$/u;

function jsonResponse(body, status, extraHeaders = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: {
      'Content-Type': 'application/json; charset=utf-8',
      'Cache-Control': 'no-store',
      ...extraHeaders,
    },
  });
}

function cancelBodyQuietly(msg) {
  msg?.body?.cancel().catch(() => {});
}

function sanitizePropValue(value) {
  if (typeof value === 'boolean') return value;
  if (typeof value === 'number') {
    return Number.isFinite(value) ? value : undefined;
  }
  if (typeof value === 'string') {
    if (value.length > 64 || CONTROL_CHAR_RE.test(value)) return undefined;
    return value;
  }
  if (Array.isArray(value)) {
    if (value.length > 16) return undefined;
    const out = [];
    for (const item of value) {
      if (typeof item !== 'string' || item.length === 0 || item.length > 32 || CONTROL_CHAR_RE.test(item)) {
        return undefined;
      }
      out.push(item);
    }
    return out;
  }
  return undefined;
}

const integerRanges = new Map([
  ['prev_active_gap', [-1, 91]], ['prev_alive_gap', [-1, 91]],
  ['active_days_7', [1, 7]], ['active_days_28', [1, 28]],
  ['alive_days_28', [1, 28]], ['history_days', [1, 28]],
]);

const origins = new Set(['fresh', 'upgrade', 'reset']);
const allowedValues = new Map([
  ['app_active.history_origin', origins], ['app_alive.alive_origin', origins],
  ['app_active.install_age_bucket', new Set(['d0', 'd1', 'd2_6', 'd7_13', 'd14_29', 'd30_89', 'd90p', 'unknown'])],
  ['app_active.age_milestone', new Set([0, 1, 2, 3, 7, 14, 30, 60, 90])],
  ['queue_dropped.kind', new Set(['bulk', 'essential'])],
  ['queue_dropped.dropped_bucket', new Set(['1_9', '10_99', '100p'])],
  ['telemetry_gap.days_bucket', new Set(['1', '2_3', '4_7', '8_30', '31p'])],
  ['update_action.reason', new Set(['fullscreen', 'presentation', 'locked', 'onboarding', 'shortcut', 'busy'])],
  ['update_action.waited_bucket', new Set(['lt1m', '1_10m', '10_60m', '1_6h', '6hp'])],
]);

function sanitizeEventValue(event, key, value) {
  const range = integerRanges.get(key);
  if (range) return Number.isInteger(value) && value >= range[0] && value <= range[1] ? value : undefined;
  const values = allowedValues.get(`${event}.${key}`);
  return values ? (values.has(value) ? value : undefined) : sanitizePropValue(value);
}

function sanitizeProperties(eventName, rawProps) {
  const allowedEventKeys = ALLOWED_EVENT_PROPS[eventName];
  const out = Object.create(null);
  if (rawProps && typeof rawProps === 'object' && !Array.isArray(rawProps)) {
    for (const [key, val] of Object.entries(rawProps)) {
      if (!ALLOWED_COMMON_PROPS.has(key) && !allowedEventKeys.has(key)) {
        continue;
      }
      const clean = sanitizeEventValue(eventName, key, val);
      if (clean !== undefined) {
        out[key] = clean;
      }
    }
  }
  // 서버 측 프라이버시 경계 강제 덮어쓰기 (IP / GeoIP / Person Profile / 스키마 버전)
  out.$ip = '0.0.0.0';
  out.$geoip_disable = true;
  out.$process_person_profile = false;
  out.schema_version = rawProps?.schema_version === 2 ? 2 : 1;
  if (out.prev_active_gap !== 0) delete out.history_origin;
  if (out.prev_alive_gap !== 0) delete out.alive_origin;
  return out;
}

function sanitizeEventItem(raw) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return null;
  }
  if (typeof raw.event !== 'string' || !ALLOWED_EVENTS.has(raw.event)) {
    return null;
  }
  const distinctId =
    typeof raw.distinct_id === 'string'
      ? raw.distinct_id
      : raw.properties && typeof raw.properties.distinct_id === 'string'
        ? raw.properties.distinct_id
        : '';
  if (!DISTINCT_ID_RE.test(distinctId)) {
    return null;
  }
  const entry = {
    event: raw.event,
    distinct_id: distinctId,
    properties: sanitizeProperties(raw.event, raw.properties),
  };
  if (typeof raw.uuid === 'string' && EVENT_UUID_RE.test(raw.uuid)) {
    entry.uuid = raw.uuid;
  }
  if (
    typeof raw.timestamp === 'string' &&
    ISO_TIMESTAMP_RE.test(raw.timestamp) &&
    Number.isFinite(Date.parse(raw.timestamp))
  ) {
    entry.timestamp = raw.timestamp;
  }
  return entry;
}

function sanitizeSiteEventItem(raw) {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) {
    return null;
  }
  if (typeof raw.event !== 'string' || !SITE_EVENTS.has(raw.event)) {
    return null;
  }
  const distinctId = typeof raw.distinct_id === 'string' ? raw.distinct_id : '';
  if (!DISTINCT_ID_RE.test(distinctId)) {
    return null;
  }
  const allowedKeys = SITE_EVENT_PROPS[raw.event];
  const properties = Object.create(null);
  const rawProps = raw.properties;
  if (rawProps && typeof rawProps === 'object' && !Array.isArray(rawProps)) {
    for (const [key, val] of Object.entries(rawProps)) {
      if (allowedKeys.has(key) && typeof val === 'string' && SITE_VALUE_RE.test(val)) {
        properties[key] = val;
      }
    }
  }
  // 사이트 이벤트는 공식 사이트에서만 오므로 환경을 고정하고, 앱과 같은 프라이버시 경계를 덮어쓴다.
  properties.environment = 'production';
  properties.$ip = '0.0.0.0';
  properties.$geoip_disable = true;
  properties.$process_person_profile = false;
  properties.schema_version = 1;
  // 브라우저 시계는 믿지 않고 수신 시각을 쓰도록 timestamp는 전달하지 않는다.
  return { event: raw.event, distinct_id: distinctId, properties };
}

async function readBodyWithLimit(request, maxBytes) {
  const rawLen = request.headers.get('content-length');
  if (rawLen !== null) {
    const trimmedLen = rawLen.trim();
    if (!/^\d+$/.test(trimmedLen)) {
      cancelBodyQuietly(request);
      return { errorStatus: 400 };
    }
    const declared = Number(trimmedLen);
    if (!Number.isSafeInteger(declared) || declared === 0) {
      cancelBodyQuietly(request);
      return { errorStatus: 400 };
    }
    if (declared > maxBytes) {
      cancelBodyQuietly(request);
      return { errorStatus: 413 };
    }
  }

  if (!request.body) {
    return { errorStatus: 400 };
  }

  const reader = request.body.getReader();
  const chunks = [];
  let total = 0;
  try {
    while (true) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!value || value.byteLength === 0) continue;
      total += value.byteLength;
      if (total > maxBytes) {
        try {
          await reader.cancel();
        } catch {
          // ignore
        }
        return { errorStatus: 413 };
      }
      chunks.push(value);
    }
  } catch {
    return { errorStatus: 400 };
  } finally {
    reader.releaseLock();
  }

  if (total === 0) {
    return { errorStatus: 400 };
  }

  if (chunks.length === 1) {
    return { text: UTF8_DECODER.decode(chunks[0]) };
  }

  const merged = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    merged.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return { text: UTF8_DECODER.decode(merged) };
}

function parseRetryAfterHeader(raw) {
  if (!raw) return '120';
  const trimmed = raw.trim();
  if (/^\d+$/.test(trimmed)) {
    const secs = Number(trimmed);
    if (!Number.isFinite(secs)) return '86400';
    return String(Math.min(86400, Math.max(1, Math.trunc(secs))));
  }
  const targetMs = Date.parse(trimmed);
  if (Number.isFinite(targetMs)) {
    const deltaSecs = Math.ceil((targetMs - Date.now()) / 1000);
    return String(Math.min(86400, Math.max(1, deltaSecs)));
  }
  return '120';
}

function resolveIngestUrl(rawUrl, allowLocalIngest) {
  const trimmed = typeof rawUrl === 'string' ? rawUrl.trim() : '';
  if (!trimmed) return DEFAULT_INGEST_URL;
  let parsed;
  try {
    parsed = new URL(trimmed);
  } catch {
    return DEFAULT_INGEST_URL;
  }
  if (parsed.username || parsed.password) return DEFAULT_INGEST_URL;
  if (parsed.protocol === 'https:') return parsed.href;
  const isLoopback =
    parsed.hostname === '127.0.0.1' || parsed.hostname === 'localhost' || parsed.hostname === '[::1]';
  if (allowLocalIngest && parsed.protocol === 'http:' && isLoopback && parsed.port !== '') {
    return parsed.href;
  }
  return DEFAULT_INGEST_URL;
}

export async function handleRequest(request, env = {}, fetchFn = fetch, opts = {}) {
  const url = new URL(request.url);
  if (url.pathname !== ALLOWED_PATH || url.search !== '') {
    cancelBodyQuietly(request);
    return jsonResponse({ ok: false, error: 'not_found' }, 404);
  }

  if (request.method !== 'POST') {
    cancelBodyQuietly(request);
    return jsonResponse({ ok: false, error: 'method_not_allowed' }, 405, { Allow: 'POST' });
  }

  if (String(env.TELEMETRY_KILL_SWITCH ?? '0') === '1') {
    cancelBodyQuietly(request);
    return jsonResponse({ ok: false, error: 'disabled' }, 503, { 'Retry-After': '3600' });
  }

  const token = typeof env.POSTHOG_PROJECT_TOKEN === 'string' ? env.POSTHOG_PROJECT_TOKEN.trim() : '';
  if (!token) {
    cancelBodyQuietly(request);
    return jsonResponse({ ok: false, error: 'not_configured' }, 503, { 'Retry-After': '3600' });
  }

  if (request.headers.get('content-encoding')) {
    cancelBodyQuietly(request);
    return jsonResponse({ ok: false, error: 'unsupported_encoding' }, 415);
  }

  const contentType = request.headers.get('content-type') ?? '';
  const mediaType = contentType.split(';', 1)[0].trim().toLowerCase();
  // 사이트 경로: 공식 사이트 Origin + text/plain(sendBeacon)일 때만. 그 밖의 비-JSON은 앱 v2 규칙대로 415.
  const siteMode = mediaType === 'text/plain' && SITE_ORIGINS.has(request.headers.get('origin') ?? '');
  if (mediaType !== 'application/json' && !siteMode) {
    cancelBodyQuietly(request);
    return jsonResponse({ ok: false, error: 'unsupported_media_type' }, 415);
  }

  const readResult = await readBodyWithLimit(request, MAX_BODY_BYTES);
  if (readResult.errorStatus === 413) {
    return jsonResponse({ ok: false, error: 'payload_too_large' }, 413);
  }
  if (readResult.errorStatus) {
    return jsonResponse({ ok: false, error: 'invalid_body' }, 400);
  }

  let parsed;
  try {
    parsed = JSON.parse(readResult.text);
  } catch {
    return jsonResponse({ ok: false, error: 'invalid_json' }, 400);
  }

  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed) || !Array.isArray(parsed.batch)) {
    return jsonResponse({ ok: false, error: 'invalid_batch' }, 400);
  }

  if (parsed.batch.length === 0 || parsed.batch.length > MAX_BATCH_SIZE) {
    return jsonResponse({ ok: false, error: 'batch_size_out_of_range' }, 400);
  }

  const sanitizedBatch = [];
  const sanitize = siteMode ? sanitizeSiteEventItem : sanitizeEventItem;
  for (const item of parsed.batch) {
    const clean = sanitize(item);
    if (clean) {
      sanitizedBatch.push(clean);
    }
  }

  if (sanitizedBatch.length === 0) {
    return jsonResponse({ ok: false, error: 'no_valid_events' }, 400);
  }

  const allowLocalIngest = String(env.TELEMETRY_ALLOW_LOCAL_INGEST ?? '0') === '1';
  const ingestUrl = resolveIngestUrl(env.POSTHOG_INGEST_URL, allowLocalIngest);

  const timeoutMs =
    Number.isFinite(opts?.upstreamTimeoutMs) && opts.upstreamTimeoutMs > 0
      ? opts.upstreamTimeoutMs
      : UPSTREAM_TIMEOUT_MS;

  // Node/Workers 이벤트 루프를 묶지 않도록 Request 생성 후 clearTimeout과 함께 AbortController 타임아웃을 적용한다.
  const controller = new AbortController();
  // 수신 요청의 IP·UA·Cookie·Origin·Referer 등 일절 복사하지 않고 새 Request 생성
  const upstreamReq = new Request(ingestUrl, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'User-Agent': PROXY_USER_AGENT,
    },
    body: JSON.stringify({
      api_key: token,
      batch: sanitizedBatch,
    }),
    signal: controller.signal,
  });

  const timer = setTimeout(() => controller.abort(), timeoutMs);
  let upstreamRes;
  try {
    upstreamRes = await fetchFn(upstreamReq);
  } catch {
    return jsonResponse({ ok: false, error: 'upstream_unreachable' }, 503, { 'Retry-After': '120' });
  } finally {
    clearTimeout(timer);
  }

  cancelBodyQuietly(upstreamRes);

  if (upstreamRes.ok) {
    return jsonResponse({ ok: true, accepted: sanitizedBatch.length }, 202);
  }

  if (upstreamRes.status === 401 || upstreamRes.status === 403) {
    return jsonResponse({ ok: false, error: 'upstream_auth_failed' }, 503, { 'Retry-After': '3600' });
  }

  if (upstreamRes.status === 400 || upstreamRes.status === 413) {
    return jsonResponse({ ok: false, error: 'rejected_by_upstream' }, upstreamRes.status);
  }

  const retryAfter = parseRetryAfterHeader(upstreamRes.headers?.get('retry-after'));
  return jsonResponse({ ok: false, error: 'upstream_unavailable' }, 503, { 'Retry-After': retryAfter });
}

export default {
  async fetch(request, env) {
    return handleRequest(request, env);
  },
};
