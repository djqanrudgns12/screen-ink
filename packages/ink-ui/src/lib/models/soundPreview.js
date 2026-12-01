import { findSoundEntryById, getSoundEntry } from './timer/soundLibrary.js';

let activeCtx = null;
let activeAudio = null;

function ensureAudioContext() {
  if (typeof window === 'undefined') return null;
  const AudioCtx = window.AudioContext || window.webkitAudioContext;
  if (!AudioCtx) return null;
  if (!activeCtx) {
    activeCtx = new AudioCtx({ latencyHint: 'interactive' });
  }
  if (activeCtx.state === 'suspended') {
    activeCtx.resume().catch(() => {});
  }
  return activeCtx;
}

/**
 * 음원 ID를 i18n 카탈로그 키(`timer.soundName.<camelCase>`)로 변환해 현지화 이름을 반환한다.
 * @param {string} id
 * @param {(key: string) => string} t
 * @param {string} [fallback]
 */
export function localizedSoundLabel(id, t, fallback = id) {
  const camel = String(id ?? '').replace(/-([a-z])/g, (_, ch) => ch.toUpperCase());
  const key = `timer.soundName.${camel}`;
  const out = t(key);
  return out === key ? fallback : out;
}

/**
 * 짧은 2단 기계식 셔터음(찰칵 소리)을 Web Audio로 재생한다.
 */
export function playShutterPreview() {
  try {
    const ctx = ensureAudioContext();
    if (!ctx) return;
    const now = ctx.currentTime;
    const clicks = [0, 0.042];
    clicks.forEach((offset, i) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(i === 0 ? 1850 : 1280, now + offset);
      osc.frequency.exponentialRampToValueAtTime(240, now + offset + 0.032);
      gain.gain.setValueAtTime(0.0001, now + offset);
      gain.gain.linearRampToValueAtTime(i === 0 ? 0.16 : 0.12, now + offset + 0.004);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + offset + 0.038);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + offset);
      osc.stop(now + offset + 0.042);
    });
  } catch {
    // 오디오 장치가 없거나 차단된 헤드리스 환경은 조용히 건너뛴다
  }
}

function playSynthFallback(role, volumeRatio) {
  try {
    const ctx = ensureAudioContext();
    if (!ctx) return;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    const v = Math.max(0.05, Math.min(0.3, volumeRatio * 0.28));
    if (role === 'tick') {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(1100, now);
      osc.frequency.exponentialRampToValueAtTime(420, now + 0.035);
      gain.gain.setValueAtTime(v, now);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.045);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now);
      osc.stop(now + 0.05);
    } else if (role === 'warning') {
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(880, now);
      gain.gain.setValueAtTime(v, now);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.24);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now);
      osc.stop(now + 0.26);
    } else {
      osc.type = 'sine';
      osc.frequency.setValueAtTime(659.25, now);
      osc.frequency.setValueAtTime(880, now + 0.12);
      gain.gain.setValueAtTime(v, now);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.48);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now);
      osc.stop(now + 0.5);
    }
  } catch {
    // 무시
  }
}

/**
 * 타이머 설정 화면 음원 미리듣기. `/audio/timer/...` 실제 WAV를 우선 재생하고,
 * 미리보기 전용 dev 서버 등 WAV 경로가 없을 때는 짧은 Web Audio 톤으로 대체한다.
 * @param {'tick'|'warning'|'end'|string} roleOrId  역할('tick'|'warning'|'end') 또는 하위호환용 음원 id
 * @param {string|number} [soundIdOrVolume]
 * @param {number} [volume=75] 0..=100
 */
export async function playTimerSoundPreview(roleOrId, soundIdOrVolume, volume = 75) {
  const hasExplicitRole =
    (roleOrId === 'tick' || roleOrId === 'warning' || roleOrId === 'end') &&
    typeof soundIdOrVolume === 'string';
  const entry = hasExplicitRole
    ? getSoundEntry(roleOrId, soundIdOrVolume)
    : (findSoundEntryById(roleOrId) ?? getSoundEntry('tick', roleOrId));
  if (!entry) return;
  const rawVolume = hasExplicitRole ? volume : (soundIdOrVolume ?? 75);
  const volRatio = Math.max(0, Math.min(1, Number(rawVolume) / 100 || 0.75));
  if (typeof Audio === 'undefined') {
    playSynthFallback(entry.role, volRatio);
    return;
  }
  try {
    if (activeAudio) {
      activeAudio.pause();
      activeAudio.currentTime = 0;
    }
    const audio = new Audio(entry.url);
    audio.volume = volRatio;
    activeAudio = audio;
    await audio.play();
  } catch {
    playSynthFallback(entry.role, volRatio);
  }
}
