// 타이머 번들 음원 카탈로그 및 역할별 기본값 (PRD §4.3 · soundManifest.json 동기화)
import manifest from './soundManifest.json' with { type: 'json' };

/** @typedef {{ id: string, label: string, group: string, role: 'tick'|'warning'|'end', url: string, sampleRate: number, durationMs: number, attackOffsetMs: number }} SoundEntry */

/** @type {readonly SoundEntry[]} */
export const TICK_SOUNDS = Object.freeze(manifest.tick);
/** @type {readonly SoundEntry[]} */
export const WARNING_SOUNDS = Object.freeze(manifest.warning);
/** @type {readonly SoundEntry[]} */
export const END_SOUNDS = Object.freeze(manifest.end);

const SOUND_INDEX = {
  tick: new Map(TICK_SOUNDS.map((s) => [s.id, s])),
  warning: new Map(WARNING_SOUNDS.map((s) => [s.id, s])),
  end: new Map(END_SOUNDS.map((s) => [s.id, s])),
};

export const SOUND_GROUP_LABELS = Object.freeze({
  clock: '시계',
  rhythm: '리듬',
  light: '가벼운',
  beep: '비프',
  tone: '알림음',
  tension: '긴장감',
  bright: '맑은',
  bell: '종소리',
  calm: '차분한',
});

export const WARNING_LEAD_OPTIONS = Object.freeze([5, 10, 20, 30, 60]);
export const WARNING_DURATION_OPTIONS = Object.freeze([0, 2, 5, 10, 20]);

/**
 * 역할(`tick`|`warning`|`end`)과 id로 음원 메타데이터(URL·attackOffsetMs·길이)를 찾는다.
 * 모르는 id는 해당 역할의 기본 첫 항목으로 안전 폴백한다.
 * @param {'tick'|'warning'|'end'} role
 * @param {string} id
 * @returns {SoundEntry}
 */
export function getSoundEntry(role, id) {
  const map = SOUND_INDEX[role] ?? SOUND_INDEX.tick;
  return map.get(id) ?? map.values().next().value;
}

/**
 * 역할 없이 id만으로 음원 메타데이터를 찾는다(미리듣기 하위호환용).
 * @param {string} id
 * @returns {SoundEntry | null}
 */
export function findSoundEntryById(id) {
  for (const map of [SOUND_INDEX.tick, SOUND_INDEX.warning, SOUND_INDEX.end]) {
    const found = map.get(id);
    if (found) return found;
  }
  return null;
}

/**
 * 역할에 속한 유효한 음원인지 검사한다.
 * @param {'tick'|'warning'|'end'} role
 * @param {string} id
 * @returns {boolean}
 */
export function isValidSoundId(role, id) {
  return Boolean(SOUND_INDEX[role]?.has(id));
}

/**
 * 시계 디자인별 추천 기본 틱 음원을 반환한다(사용자가 명시적으로 바꾼 뒤에는 설정 우선).
 * @param {'aperture'|'flip'|'vernier'|'swiss'} face
 * @returns {string}
 */
export function recommendedTickForFace(face) {
  if (face === 'flip') return 'flip-clack';
  if (face === 'vernier') return 'small-tick';
  return 'clock-closeup';
}
