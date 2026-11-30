import apertureBezelDark from '../assets/timer/aperture-bezel-dark.webp';
import apertureBezelLight from '../assets/timer/aperture-bezel-light.webp';
import flapChassis from '../assets/timer/flap-chassis.webp';
import swissBezel from '../assets/timer/swiss-bezel.webp';
import vernierRailDark from '../assets/timer/vernier-rail-dark.webp';
import vernierRailLight from '../assets/timer/vernier-rail-light.webp';

/** 타이머 설정 카드에서 사용하는 4종 실사진 베젤·레일 에셋 */
export const TIMER_FACE_PREVIEWS = [
  {
    id: 'aperture',
    nameKey: 'timer.face.aperture',
    descKey: 'page.timer.faceDesc.aperture',
    sample: '05:00',
    lightAsset: apertureBezelLight,
    darkAsset: apertureBezelDark,
  },
  {
    id: 'flip',
    nameKey: 'timer.face.flip',
    descKey: 'page.timer.faceDesc.flip',
    sample: '10:00',
    lightAsset: flapChassis,
    darkAsset: flapChassis,
  },
  {
    id: 'vernier',
    nameKey: 'timer.face.vernier',
    descKey: 'page.timer.faceDesc.vernier',
    sample: '03:00',
    lightAsset: vernierRailLight,
    darkAsset: vernierRailDark,
  },
  {
    id: 'swiss',
    nameKey: 'timer.face.swiss',
    descKey: 'page.timer.faceDesc.swiss',
    sample: '15:00',
    lightAsset: swissBezel,
    darkAsset: swissBezel,
  },
];
