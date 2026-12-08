// 도구 세부 지표(category·metric) 이름표와 도구 설명.
// 문구는 i18n(adminStats.detail.*·adminStats.detailCat.*·adminStats.toolMeta.*)에 있고, 부를 때마다 언어를 읽는다.
import { t } from '../../../i18n/index.svelte.js';
import { TOOL_IDS } from '../../../models/adminStats.js';
import { camel, channelLabel, keyPart, toolName, tOr } from '../format.js';

/** 도구 id → 세부 지표 분류(category) */
export const TOOL_DETAIL_CATEGORY = Object.freeze(
  /** @type {Record<string, string>} */ ({
    capture_region: 'capture',
    capture_quick: 'capture',
    capture_annotate: 'capture',
    capture_toast: 'capture_toast',
    draw: 'draw',
    board: 'board',
    live_zoom: 'live_zoom',
    pin: 'pin',
    topmost: 'topmost',
    timer: 'timer',
    record: 'record',
    system_ui: 'update',
  }),
);

/**
 * @typedef {object} ToolMeta
 * @property {string} id
 * @property {string} name
 * @property {string} description
 * @property {string} detailCategory
 */

/** 도구 id → 이름·설명·세부 분류(모르는 id면 null) */
export function toolMeta(/** @type {string} */ id) {
  if (!TOOL_IDS.includes(id)) return null;
  return /** @type {ToolMeta} */ ({
    id,
    name: toolName(id),
    description: t(`adminStats.toolMeta.${camel(id)}.desc`),
    detailCategory: TOOL_DETAIL_CATEGORY[id],
  });
}

/** 세부 분류 이름(모르는 값은 그대로) */
export function detailCategoryLabel(/** @type {string} */ category) {
  return tOr(`adminStats.detailCat.${keyPart(category)}`, String(category));
}

/** 표 한 칸 찾기: 있으면 번역, 없으면 원래 값 */
function lookup(/** @type {string} */ table, /** @type {string | undefined} */ raw) {
  const s = raw ?? '';
  const key = `adminStats.detail.${table}.${keyPart(s)}`;
  const out = t(key);
  return out === key ? { text: s, known: false } : { text: out, known: true };
}

/** 문장 틀 */
function fmt(/** @type {string} */ name, /** @type {Record<string, string>} */ params) {
  return t(`adminStats.detail.fmt.${name}`, params);
}

/**
 * 세부 지표 하나의 읽기 쉬운 이름. raw는 원래 지표 문자열(툴팁용), isUnknown은 표에 없는 값이 섞였는지.
 * @param {string} category
 * @param {string} metric
 * @returns {{ label: string, raw: string, isUnknown: boolean }}
 */
export function detailLabel(category, metric) {
  const raw = String(metric);
  const parts = raw.split(':');
  const p = (/** @type {number} */ i) => parts[i] ?? '';
  const out = (/** @type {string} */ label, /** @type {boolean} */ isUnknown) => ({ label, raw, isUnknown });

  if (category === 'capture') {
    if (parts[0] === 'quick') {
      const mode = lookup('quickMode', parts[1]);
      const extras = parts
        .slice(2)
        .map((x) => (x === 'blocked' ? t('adminStats.detail.quickBlocked') : t('adminStats.detail.quickFallback', { mode: x })));
      const label = extras.length ? fmt('quickExtra', { mode: mode.text, extras: extras.join(', ') }) : fmt('quick', { mode: mode.text });
      return out(label, !mode.known);
    }
    if (parts[0] === 'annot') {
      const list = (parts[1] || 'none')
        .split(',')
        .filter(Boolean)
        .map((x) => lookup('annotTool', x).text);
      return out(fmt('annot', { tools: list.join(' + ') }), false);
    }
    if (parts[0] === 'color') {
      return out(fmt('color', { action: lookup('colorAction', parts[1]).text, format: (parts[2] ?? 'hex').toUpperCase() }), false);
    }
    if (parts[0] === 'restored') return out(t('adminStats.detail.captureRestored'), false);
    const kind = lookup('captureKind', parts[0]).text;
    const output = lookup('output', parts[1]);
    const format = (parts[2] ?? 'png').toUpperCase();
    const flags = parts.slice(3).map((x) => lookup('captureFlag', x).text);
    const params = { kind, output: output.text, format };
    return out(flags.length ? fmt('captureFlags', { ...params, flags: flags.join('+') }) : fmt('capture', params), !output.known);
  }

  if (category === 'capture_toast') {
    const action = lookup('toastAction', parts[0]);
    const base = action.known ? action.text : fmt('toastOther', { action: p(0) });
    return out(parts[1] === 'override' ? fmt('toastOverride', { label: base }) : base, !action.known);
  }

  if (category === 'draw') {
    if (parts[0] === 'export') return out(fmt('drawExport', { output: lookup('output', parts[1]).text }), false);
    if (parts[0] === 'restore') {
      return out(fmt('drawRestore', { via: t(`adminStats.detail.restoreVia.${parts[1] === 'hotkey' ? 'hotkey' : 'session'}`) }), false);
    }
    const source = lookup('source', parts[0]);
    const strokes = parts.find((x) => x.startsWith('strokes='))?.replace('strokes=', '') ?? '0';
    const tags = parts
      .slice(1)
      .filter((x) => !x.startsWith('strokes='))
      .map((x) => lookup('drawTag', x).text);
    const params = { source: source.text, strokes };
    return out(tags.length ? fmt('drawSessionTags', { ...params, tags: tags.join(', ') }) : fmt('drawSession', params), !source.known);
  }

  if (category === 'board') {
    const tpl = lookup('boardTpl', parts[0] === 'tpl' ? parts[1] : parts[0]);
    return out(fmt(parts.includes('switched') ? 'boardSwitched' : 'board', { template: tpl.text }), !tpl.known);
  }

  if (category === 'live_zoom') {
    const scale = (parts[0] === 'scale' ? p(1) : p(0)).replace('_', '~');
    const flags = parts.slice(2).map((x) => lookup('zoomFlag', x).text);
    return out(flags.length ? fmt('zoomFlags', { scale, flags: flags.join(' · ') }) : fmt('zoom', { scale }), false);
  }

  if (category === 'pin') {
    if (parts[0] === 'act') {
      const act = lookup('pinAction', parts[1]);
      return out(act.known ? act.text : fmt('pinActOther', { action: p(1) }), !act.known);
    }
    const kind = lookup('pinKind', parts[0]);
    const theme = lookup('pinTheme', parts[1]);
    return out(fmt('pin', { kind: kind.known ? kind.text : fmt('pinKindOther', { kind: p(0) }), theme: theme.text }), !theme.known);
  }

  if (category === 'topmost') {
    const act = lookup('topmostAction', parts[0]);
    return out(fmt('topmost', { action: act.text, source: lookup('source', parts[1]).text }), !act.known);
  }

  if (category === 'timer') {
    if (parts[0] === 'win') {
      const act = lookup('timerAction', parts[1]);
      return out(act.known ? act.text : fmt('timerWinOther', { action: p(1) }), !act.known);
    }
    const mode = t(`adminStats.detail.timerMode.${parts[0] === 'stopwatch' ? 'stopwatch' : 'countdown'}`);
    return out(fmt('timer', { mode, face: p(1), action: lookup('timerAction', parts[2]).text }), false);
  }

  if (category === 'record') {
    if (parts[0] === 'started') return out(fmt('recordStarted', { target: p(1), quality: p(2) }), false);
    if (parts[0] === 'discarded') return out(t('adminStats.detail.recordDiscarded'), false);
    if (parts[0] === 'recovered') return out(fmt('recordRecovered', { action: p(1) }), false);
    return out(fmt('recordFinished', { duration: p(0), reason: p(1) }), false);
  }

  if (category === 'update') {
    const act = lookup('updateAction', parts[0]);
    const params = { action: act.text, channel: channelLabel(p(1)) };
    return out(parts[2] ? fmt('updateErr', { ...params, code: parts[2] }) : fmt('update', params), !act.known);
  }

  return out(raw, true);
}
