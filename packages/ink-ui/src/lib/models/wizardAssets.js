// 시작 마법사(OnboardingWizard) 실사용 WebP 사진 및 썸네일 정적 매핑
// WebKit/Tauri 지연 페인트 방지를 위해 모든 이미지는 <img decoding="async" />(loading="lazy" 미사용)로 즉시 디코드한다.
import koCapture from '../assets/wizard/ko-capture.webp';
import koDraw from '../assets/wizard/ko-draw.webp';
import koZoom from '../assets/wizard/ko-zoom.webp';
import koBoard from '../assets/wizard/ko-board.webp';
import enCapture from '../assets/wizard/en-capture.webp';
import enDraw from '../assets/wizard/en-draw.webp';
import enZoom from '../assets/wizard/en-zoom.webp';
import enBoard from '../assets/wizard/en-board.webp';
import guideRecord from '../assets/guides/guide-03-record.webp';
import guidePin from '../assets/guides/guide-07-pin.webp';
import guideTimer from '../assets/guides/guide-08-timer.webp';

import boardWhiteDot from '../assets/boards/white-dot-thumb.webp';
import boardGreenChalk from '../assets/boards/green-chalk-thumb.webp';
import boardBlackSlate from '../assets/boards/black-slate-thumb.webp';
import boardPaperGrid from '../assets/boards/paper-grid-thumb.webp';
import boardBlueDot from '../assets/boards/blue-dot-thumb.webp';

import timerApertureDark from '../assets/timer/aperture-bezel-dark.webp';
import timerApertureLight from '../assets/timer/aperture-bezel-light.webp';
import timerFlip from '../assets/timer/flap-chassis.webp';
import timerVernierDark from '../assets/timer/vernier-rail-dark.webp';
import timerVernierLight from '../assets/timer/vernier-rail-light.webp';
import timerSwiss from '../assets/timer/swiss-bezel.webp';

/**
 * 현재 언어(`ko` | `en`)에 맞는 시작 마법사 실사용 사진 세트를 돌려준다.
 * @param {string} [lang]
 */
export function getWizardPhotos(lang = 'ko') {
  const isEn = String(lang).toLowerCase().startsWith('en');
  return {
    capture: isEn ? enCapture : koCapture,
    record: guideRecord,
    draw: isEn ? enDraw : koDraw,
    zoom: isEn ? enZoom : koZoom,
    board: isEn ? enBoard : koBoard,
    pin: guidePin,
    timer: guideTimer,
  };
}

/** @type {Readonly<Record<string, string>>} */
export const WIZARD_BOARD_THUMBS = Object.freeze({
  'white-dot': boardWhiteDot,
  'green-chalk': boardGreenChalk,
  'black-slate': boardBlackSlate,
  'paper-grid': boardPaperGrid,
  'blue-dot': boardBlueDot,
});

/**
 * @param {boolean} [dark=false]
 * @returns {Readonly<Record<string, string>>}
 */
export function getWizardTimerThumbs(dark = false) {
  return {
    aperture: dark ? timerApertureDark : timerApertureLight,
    flip: timerFlip,
    vernier: dark ? timerVernierDark : timerVernierLight,
    swiss: timerSwiss,
  };
}
