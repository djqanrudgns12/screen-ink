// 앱 진입점 — 창 하나에 화면 하나(?view=popover|settings|island|overlay|pin). UI는 InkClient(Tauri)만 안다.
import './app.css';
import { mount } from 'svelte';
import { createTauriClient } from '@screen-ink/client/tauri';
import { invoke } from '@tauri-apps/api/core';
import { ensureLangLoaded, setLang } from '@screen-ink/ui/i18n/index.svelte.js';
import App from './App.svelte';

// R-LOG-1: 타이머 제목·설명·남은 시간 등 민감 문자열을 ui_log 및 진단 ZIP 직렬화 전에 마스킹한다.
const scrubSensitive = (raw) => {
  let msg = String(raw ?? '');
  const map = typeof window !== 'undefined' ? window.__INK_REDACT_STRINGS__ : null;
  if (map instanceof Map) {
    for (const tokens of map.values()) {
      if (!Array.isArray(tokens)) continue;
      for (const tok of tokens) {
        if (tok && tok.length >= 2 && msg.includes(tok)) {
          msg = msg.replaceAll(tok, '[REDACTED]');
        }
      }
    }
  }
  return msg.slice(0, 400);
};

// 화면 오류를 앱 로그로(진단 — 개발 도구를 못 여는 사용자 PC에서도 로그 하나로 본다)
const uiLog = (level, message) => {
  const safe = scrubSensitive(message);
  if (typeof window !== 'undefined') {
    window.__INK_LAST_SCRUBBED_LOGS__ = [...(window.__INK_LAST_SCRUBBED_LOGS__ ?? []).slice(-9), { level, message: safe }];
  }
  if (typeof window !== 'undefined' && window.__TAURI_INTERNALS__) {
    return invoke('plugin:screen-ink|ui_log', { level, message: safe }).catch(() => {});
  }
  return Promise.resolve();
};
window.addEventListener('error', (e) => uiLog('error', `${e.message} @ ${e.filename?.split('/').pop() ?? ''}:${e.lineno ?? 0}`));
window.addEventListener('unhandledrejection', (e) => uiLog('error', `unhandled: ${e.reason?.stack ?? e.reason}`));
const consoleError = console.error.bind(console);
console.error = (...args) => {
  consoleError(...args);
  uiLog('warn', args.map((a) => (a instanceof Error ? a.stack ?? a.message : String(a))).join(' '));
};

const params = new URLSearchParams(location.search);
const view = params.get('view') ?? 'settings';
const initialLang = params.get('lang') === 'en' ? 'en' : 'ko';
setLang(initialLang);
document.documentElement.dataset.view = view;

const isTauri = typeof window !== 'undefined' && Boolean(window.__TAURI_INTERNALS__);
async function bootstrap() {
  const i18nReady = ensureLangLoaded(initialLang);
  let client;
  if (isTauri) {
    client = createTauriClient({ view });
  } else if (import.meta.env.DEV || import.meta.env.VITE_ALLOW_FAKE_CLIENT === '1') {
    const { createFakeClient } = await import('@screen-ink/client/fake');
    const previewPlatform = params.get('platform') === 'macos' ? 'macos' : params.get('platform') === 'windows' ? 'windows' : navigator.platform?.toLowerCase().includes('mac') ? 'macos' : 'windows';
    client = createFakeClient({ platform: previewPlatform, lang: initialLang, adminStatsDemo: params.get('adminStats') === 'demo' });
    const themeQ = params.get('theme');
    const scaleQ = params.get('textScale');
    if (themeQ === 'light' || themeQ === 'dark' || themeQ === 'system') {
      void client.updateSetting('general.theme', themeQ);
    }
    if (scaleQ === 'large' || scaleQ === 'normal') {
      void client.updateSetting('general.textScale', scaleQ);
    }
  } else {
    const root = document.getElementById('app');
    if (root) {
      root.textContent = 'ShookShok 운영 번들은 Tauri 앱 안에서만 실행됩니다 (Tauri runtime required).';
    }
    return;
  }

  // 언어 파일을 못 읽어도 창은 띄운다(문구는 키로 대체되고 다음 전환 때 다시 불러온다).
  await i18nReady.catch((err) => console.error('i18n 카탈로그 로드 실패', err));

  const rawStep = params.get('step');
  const parsedStep = rawStep !== null && rawStep !== '' && Number.isFinite(Number(rawStep)) ? Number(rawStep) : null;

  mount(App, {
    target: document.getElementById('app'),
    props: {
      client,
      view,
      standby: params.get('standby') === '1',
      firstRun: params.get('first') === '1',
      initialTab: params.get('tab') ?? undefined,
      wizardStep: parsedStep,
      wizardReplay: params.get('replay') === '1',
      monitorId: Number(params.get('monitor') ?? 0),
      pinId: Number(params.get('pin') ?? 0),
      timerId: Number(params.get('id') ?? 1),
      initialTab: params.get('tab') ?? 'capture',
    },
  });
}

void bootstrap();

// 글 상자 초점(R2-TXT-0): 맥은 웹뷰 입력 문맥을 바로잡는다(한글 조합), Windows는 할 일 없음
window.addEventListener('ink-text-focus', (e) => {
  void invoke('plugin:screen-ink|text_focus', { place: String(e.detail ?? '') }).catch(() => {});
});
