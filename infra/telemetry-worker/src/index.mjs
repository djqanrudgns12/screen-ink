export const MAX_BODY_BYTES = 32 * 1024;
export const MAX_BATCH_SIZE = 50;
export const ALLOWED_PATH = '/v1/batch';
export const DEFAULT_INGEST_URL = 'https://us.i.posthog.com/batch/';
export const PROXY_USER_AGENT = 'Shookshok-Telemetry-Proxy/1';

const DISTINCT_ID_RE = /^[a-zA-Z0-9._:-]{8,128}$/;

export const ALLOWED_COMMON_PROPS = new Set([
  'schema_version',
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
  app_active: new Set([]),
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
  onboarding_step: new Set(['step']),
  ui_surface_opened: new Set(['surface', 'key']),
  update_action: new Set(['action', 'channel', 'error_code']),
});

export const ALLOWED_EVENTS = new Set(Object.keys(ALLOWED_EVENT_PROPS));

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

function sanitizePropValue(value) {
  if (typeof value === 'boolean') return value;
  if (typeof value === 'number') {
    return Number.isFinite(value) ? value : undefined;
  }
  if (typeof value === 'string') {
    if (value.length > 64) return undefined;
    return value;
  }
  if (Array.isArray(value)) {
    if (value.length > 16) return undefined;
    const out = [];
    for (const item of value) {
      if (typeof item !== 'string' || item.length === 0 || item.length > 32) {
        return undefined;
      }
      out.push(item);
    }
    return out;
  }
  return undefined;
}

function sanitizeProperties(eventName, rawProps) {
  const allowedEventKeys = ALLOWED_EVENT_PROPS[eventName];
  const out = {};
  if (rawProps && typeof rawProps === 'object' && !Array.isArray(rawProps)) {
    for (const [key, val] of Object.entries(rawProps)) {
      if (!ALLOWED_COMMON_PROPS.has(key) && !allowedEventKeys.has(key)) {
        continue;
      }
      const clean = sanitizePropValue(val);
      if (clean !== undefined) {
        out[key] = clean;
      }
    }
  }
  // 서버 측 프라이버시 경계 강제 덮어쓰기 (IP / GeoIP / Person Profile 비활성화)
  out.$ip = '0.0.0.0';
  out.$geoip_disable = true;
  out.$process_person_profile = false;
  out.schema_version = 1;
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
  if (typeof raw.timestamp === 'string' && raw.timestamp.length >= 10 && raw.timestamp.length <= 40) {
    entry.timestamp = raw.timestamp;
  }
  return entry;
}

async function readBodyWithLimit(request, maxBytes) {
  const rawLen = request.headers.get('content-length');
  if (rawLen !== null) {
    const declared = Number(rawLen);
    if (!Number.isFinite(declared) || declared < 0) {
      return { errorStatus: 400 };
    }
    if (declared > maxBytes) {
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
  }

  if (total === 0) {
    return { errorStatus: 400 };
  }

  const merged = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    merged.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return { text: new TextDecoder('utf-8', { fatal: false }).decode(merged) };
}

function parseRetryAfterHeader(raw) {
  if (!raw) return '120';
  const trimmed = raw.trim();
  if (/^\d{1,5}$/.test(trimmed)) {
    const secs = Math.min(86400, Math.max(1, Number(trimmed)));
    return String(secs);
  }
  return '120';
}

export async function handleRequest(request, env = {}, fetchFn = fetch) {
  const url = new URL(request.url);
  if (url.pathname !== ALLOWED_PATH || url.search !== '') {
    return jsonResponse({ ok: false, error: 'not_found' }, 404);
  }

  if (request.method !== 'POST') {
    return jsonResponse({ ok: false, error: 'method_not_allowed' }, 405, { Allow: 'POST' });
  }

  if (String(env.TELEMETRY_KILL_SWITCH ?? '0') === '1') {
    return jsonResponse({ ok: false, error: 'disabled' }, 503, { 'Retry-After': '3600' });
  }

  if (request.headers.get('content-encoding')) {
    return jsonResponse({ ok: false, error: 'unsupported_encoding' }, 415);
  }

  const contentType = request.headers.get('content-type') ?? '';
  if (!contentType.toLowerCase().startsWith('application/json')) {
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
  for (const item of parsed.batch) {
    const clean = sanitizeEventItem(item);
    if (clean) {
      sanitizedBatch.push(clean);
    }
  }

  if (sanitizedBatch.length === 0) {
    return jsonResponse({ ok: false, error: 'no_valid_events' }, 400);
  }

  const token = typeof env.POSTHOG_PROJECT_TOKEN === 'string' ? env.POSTHOG_PROJECT_TOKEN.trim() : '';
  if (!token) {
    return jsonResponse({ ok: false, error: 'not_configured' }, 503, { 'Retry-After': '3600' });
  }

  const ingestUrl =
    typeof env.POSTHOG_INGEST_URL === 'string' && env.POSTHOG_INGEST_URL.startsWith('https://')
      ? env.POSTHOG_INGEST_URL
      : DEFAULT_INGEST_URL;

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
  });

  let upstreamRes;
  try {
    upstreamRes = await fetchFn(upstreamReq);
  } catch {
    return jsonResponse({ ok: false, error: 'upstream_unreachable' }, 503, { 'Retry-After': '120' });
  }

  if (upstreamRes.ok) {
    return jsonResponse({ ok: true, accepted: sanitizedBatch.length }, 202);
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
