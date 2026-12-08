// ShookShok 오리지널 시그니처 팩 (~85종) 생성기.
// - 수채화/파스텔 장식, 마스킹테이프/리본/압정, 형광 브러시 강조선, 마스코트 스티커(SVG)
// - 한국어 수업 도장 25종(내장 폰트 + Resvg + cwebp로 256x256 투명 WebP 래스터화, SVG <text> 0건)
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const DEFAULT_TOOLS_DIR = process.env.ELEMENTS_TOOLS_DIR || path.join(os.tmpdir(), 'shookshok-elements-tools');
const DEFAULT_OUT_DIR = process.env.ELEMENTS_SIGNATURE_DIR || path.join(os.tmpdir(), 'shookshok-elements-cache', 'signature-pack');

const require = createRequire(path.join(DEFAULT_TOOLS_DIR, 'package.json'));
const { Resvg } = require('@resvg/resvg-js');

const FONT_PAPERLOGY = path.join(ROOT, 'packages/ink-ui/src/lib/fonts/pdf/Paperlogy-6SemiBold.ttf');
const FONT_FREESENTATION = path.join(ROOT, 'packages/ink-ui/src/lib/fonts/pdf/Freesentation-6SemiBold.ttf');

function makeSvg(viewBox, body, size = 128) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox}" width="${size}" height="${size}">${body}</svg>`;
}

function buildWatercolorItems() {
  const specs = [
    { slug: 'cloud-sky', ko: '수채화 하늘 구름', en: 'watercolor sky cloud', c1: '#E0F2FE', c2: '#7DD3FC', tags: ['구름', '하늘', '파스텔'] },
    { slug: 'cloud-blush', ko: '수채화 분홍 구름', en: 'watercolor pink cloud', c1: '#FCE7F3', c2: '#F9A8D4', tags: ['구름', '분홍', '파스텔'] },
    { slug: 'cloud-mint', ko: '수채화 민트 구름', en: 'watercolor mint cloud', c1: '#D1FAE5', c2: '#6EE7B7', tags: ['구름', '민트', '파스텔'] },
    { slug: 'cloud-butter', ko: '수채화 노랑 구름', en: 'watercolor cream cloud', c1: '#FEF9C3', c2: '#FDE047', tags: ['구름', '노랑', '파스텔'] },
  ];
  const items = specs.map((s, idx) => ({
    id: `sig-${s.slug}`,
    ext: 'svg',
    category: 'watercolor',
    style: 'watercolor',
    recolorable: false,
    koName: s.ko,
    enName: s.en,
    tags: ['수채화', '감성', '배경', ...s.tags],
    data: makeSvg('0 0 160 110', `<defs><radialGradient id="wc${idx}" cx="50%" cy="45%" r="55%"><stop offset="0%" stop-color="${s.c1}" stop-opacity="0.96"/><stop offset="68%" stop-color="${s.c2}" stop-opacity="0.72"/><stop offset="100%" stop-color="${s.c2}" stop-opacity="0"/></radialGradient></defs><g><circle cx="48" cy="60" r="34" fill="url(#wc${idx})"/><circle cx="82" cy="46" r="40" fill="url(#wc${idx})"/><circle cx="114" cy="62" r="31" fill="url(#wc${idx})"/><ellipse cx="80" cy="70" rx="56" ry="26" fill="${s.c1}" fill-opacity="0.65"/></g>`, 160),
  }));

  const blobs = [
    ['blob-peach', '복숭아 수채화 얼룩', 'peach watercolor splash', '#FED7AA', '#FB923C'],
    ['blob-lavender', '보라 수채화 얼룩', 'lavender watercolor splash', '#E9D5FF', '#C084FC'],
    ['blob-aqua', '아쿠아 수채화 얼룩', 'aqua watercolor splash', '#CFFAFE', '#22D3EE'],
    ['blob-lemon', '레몬 수채화 얼룩', 'lemon watercolor splash', '#FEF08A', '#FACC15'],
    ['blob-rose', '장미 수채화 얼룩', 'rose watercolor splash', '#FFE4E6', '#FB7185'],
    ['blob-sage', '세이지 수채화 얼룩', 'sage watercolor splash', '#DCFCE7', '#4ADE80'],
  ];
  blobs.forEach(([slug, ko, en, c1, c2], i) => {
    items.push({
      id: `sig-${slug}`,
      ext: 'svg',
      category: 'watercolor',
      style: 'watercolor',
      recolorable: false,
      koName: ko,
      enName: en,
      tags: ['수채화', '얼룩', '배경', '물감', '파스텔'],
      data: makeSvg('0 0 128 128', `<defs><radialGradient id="bl${i}" cx="45%" cy="45%" r="52%"><stop offset="0%" stop-color="${c1}" stop-opacity="0.95"/><stop offset="75%" stop-color="${c2}" stop-opacity="0.58"/><stop offset="100%" stop-color="${c2}" stop-opacity="0"/></radialGradient></defs><path d="M24,62 C18,34 45,16 74,22 C104,28 114,54 106,80 C98,104 68,112 43,102 C25,94 29,78 24,62Z" fill="url(#bl${i})"/><circle cx="94" cy="30" r="9" fill="${c2}" fill-opacity="0.35"/><circle cx="32" cy="98" r="6" fill="${c2}" fill-opacity="0.3"/>`),
    });
  });

  const sparkles = [
    ['sparkle-gold', '금빛 반짝이', 'gold sparkle cluster', '#FBBF24', '#FEF08A'],
    ['sparkle-pink', '분홍 반짝이', 'pink sparkle cluster', '#F472B6', '#FBCFE8'],
    ['sparkle-sky', '하늘 반짝이', 'sky sparkle cluster', '#38BDF8', '#BAE6FD'],
    ['confetti-party', '파티 꽃가루', 'party confetti', '#FB7185', '#34D399'],
    ['rainbow-pastel', '파스텔 무지개', 'pastel rainbow', '#FDA4AF', '#93C5FD'],
    ['sun-warm', '따뜻한 햇살', 'warm sunshine', '#F59E0B', '#FDE68A'],
  ];
  sparkles.forEach(([slug, ko, en, c1, c2]) => {
    const body = slug === 'rainbow-pastel'
      ? `<path d="M18 92 A46 46 0 0 1 110 92" fill="none" stroke="#FDA4AF" stroke-width="11" stroke-linecap="round"/><path d="M29 92 A35 35 0 0 1 99 92" fill="none" stroke="#FDE047" stroke-width="10" stroke-linecap="round"/><path d="M40 92 A24 24 0 0 1 88 92" fill="none" stroke="#93C5FD" stroke-width="10" stroke-linecap="round"/>`
      : slug === 'confetti-party'
        ? `<g><rect x="24" y="26" width="12" height="12" rx="3" transform="rotate(20 30 32)" fill="#FB7185"/><circle cx="64" cy="24" r="7" fill="#FBBF24"/><rect x="88" y="34" width="14" height="8" rx="3" transform="rotate(-28 95 38)" fill="#60A5FA"/><circle cx="38" cy="76" r="8" fill="#34D399"/><rect x="74" y="72" width="12" height="12" rx="3" transform="rotate(40 80 78)" fill="#A78BFA"/><path d="M56 50 L62 62 L74 64 L64 72 L66 84 L56 76 L46 84 L48 72 L38 64 L50 62Z" fill="#F472B6"/></g>`
        : slug === 'sun-warm'
          ? `<g><circle cx="64" cy="64" r="28" fill="${c1}"/><circle cx="64" cy="64" r="22" fill="${c2}" opacity="0.5"/><g stroke="${c1}" stroke-width="7" stroke-linecap="round"><line x1="64" y1="14" x2="64" y2="26"/><line x1="64" y1="102" x2="64" y2="114"/><line x1="14" y1="64" x2="26" y2="64"/><line x1="102" y1="64" x2="114" y2="64"/><line x1="28" y1="28" x2="37" y2="37"/><line x1="91" y1="91" x2="100" y2="100"/><line x1="100" y1="28" x2="91" y2="37"/><line x1="37" y1="91" x2="28" y2="100"/></g></g>`
          : `<g><path d="M64 14 Q67 57 110 60 Q67 63 64 106 Q61 63 18 60 Q61 57 64 14Z" fill="${c1}"/><path d="M30 22 Q32 34 44 36 Q32 38 30 50 Q28 38 16 36 Q28 34 30 22Z" fill="${c2}"/><circle cx="96" cy="92" r="7" fill="${c2}"/></g>`;
    items.push({
      id: `sig-${slug}`,
      ext: 'svg',
      category: 'watercolor',
      style: 'sticker',
      recolorable: false,
      koName: ko,
      enName: en,
      tags: ['반짝', '장식', '강조', '날씨'],
      data: makeSvg('0 0 128 128', body),
    });
  });

  return items;
}

function buildStationeryItems() {
  const tapes = [
    ['tape-mint', '민트 마스킹테이프', 'mint masking tape', '#A7F3D0', '#6EE7B7'],
    ['tape-pink', '분홍 마스킹테이프', 'pink masking tape', '#FBCFE8', '#F9A8D4'],
    ['tape-butter', '노랑 마스킹테이프', 'yellow masking tape', '#FEF08A', '#FDE047'],
    ['tape-kraft', '크래프트 테이프', 'kraft paper tape', '#FDE68A', '#D97706'],
    ['tape-dot', '도트 마스킹테이프', 'polka dot tape', '#DBEAFE', '#60A5FA'],
    ['tape-stripe', '줄무늬 마스킹테이프', 'striped tape', '#FCE7F3', '#F472B6'],
  ];
  const items = tapes.map(([slug, ko, en, bg, accent], idx) => {
    const deco = idx === 4
      ? `<circle cx="38" cy="36" r="5" fill="${accent}" opacity="0.55"/><circle cx="72" cy="48" r="5" fill="${accent}" opacity="0.55"/><circle cx="106" cy="36" r="5" fill="${accent}" opacity="0.55"/><circle cx="140" cy="48" r="5" fill="${accent}" opacity="0.55"/>`
      : idx === 5
        ? `<g stroke="${accent}" stroke-width="5" opacity="0.45"><line x1="30" y1="22" x2="18" y2="62"/><line x1="56" y1="22" x2="44" y2="62"/><line x1="82" y1="22" x2="70" y2="62"/><line x1="108" y1="22" x2="96" y2="62"/><line x1="134" y1="22" x2="122" y2="62"/></g>`
        : `<rect x="16" y="24" width="144" height="36" fill="none" stroke="${accent}" stroke-opacity="0.3" stroke-width="2"/>`;
    return {
      id: `sig-${slug}`,
      ext: 'svg',
      category: 'stationery',
      style: 'sticker',
      recolorable: false,
      koName: ko,
      enName: en,
      tags: ['테이프', '마스킹테이프', '문구', '메모', '꾸미기'],
      data: makeSvg('0 0 176 84', `<polygon points="16,22 162,22 156,31 164,42 156,52 162,62 16,62 22,52 14,42 22,31" fill="${bg}" fill-opacity="0.92"/>${deco}`, 176),
    };
  });

  const pinsAndNotes = [
    ['pin-red', '빨간 압정', 'red pushpin', '#EF4444', '#991B1B'],
    ['pin-blue', '파란 압정', 'blue pushpin', '#3B82F6', '#1E40AF'],
    ['pin-gold', '노란 압정', 'yellow pushpin', '#F59E0B', '#B45309'],
    ['clip-silver', '은색 종이 클립', 'paper clip', '#94A3B8', '#475569'],
  ];
  pinsAndNotes.forEach(([slug, ko, en, c1, c2]) => {
    const body = slug === 'clip-silver'
      ? `<path d="M52 28 L52 84 A16 16 0 0 0 84 84 L84 36 A11 11 0 0 0 62 36 L62 80 A6 6 0 0 0 74 80 L74 42" fill="none" stroke="${c2}" stroke-width="7" stroke-linecap="round"/><path d="M52 28 L52 84 A16 16 0 0 0 84 84 L84 36 A11 11 0 0 0 62 36 L62 80 A6 6 0 0 0 74 80 L74 42" fill="none" stroke="${c1}" stroke-width="3.5" stroke-linecap="round"/>`
      : `<g><path d="M64 76 L64 112" stroke="#64748B" stroke-width="6" stroke-linecap="round"/><ellipse cx="64" cy="72" rx="28" ry="12" fill="${c2}"/><path d="M44 42 L84 42 L76 70 L52 70Z" fill="${c1}"/><ellipse cx="64" cy="36" rx="22" ry="10" fill="${c1}"/><ellipse cx="58" cy="34" rx="8" ry="3.5" fill="#FFFFFF" opacity="0.45"/></g>`;
    items.push({
      id: `sig-${slug}`,
      ext: 'svg',
      category: 'stationery',
      style: 'sticker',
      recolorable: false,
      koName: ko,
      enName: en,
      tags: ['압정', '핀', '클립', '고정', '문구'],
      data: makeSvg('0 0 128 128', body),
    });
  });

  const ribbons = [
    ['ribbon-blue', '파란 제목 리본', 'blue title ribbon', '#3B82F6', '#1D4ED8'],
    ['ribbon-coral', '코랄 제목 리본', 'coral title ribbon', '#F43F5E', '#BE123C'],
    ['ribbon-gold', '골드 제목 리본', 'gold title ribbon', '#F59E0B', '#B45309'],
    ['bookmark-red', '빨간 책갈피 깃발', 'red bookmark flag', '#EF4444', '#B91C1C'],
    ['tag-kraft', '가격표 이름표 택', 'craft label tag', '#FDE68A', '#B45309'],
    ['note-corner', '접힌 메모지', 'folded sticky note', '#FEF08A', '#EAB308'],
  ];
  ribbons.forEach(([slug, ko, en, c1, c2]) => {
    const body = slug.startsWith('ribbon-')
      ? `<polygon points="10,48 34,48 34,88 10,88 22,68" fill="${c2}"/><polygon points="182,48 158,48 158,88 182,88 170,68" fill="${c2}"/><rect x="26" y="34" width="140" height="44" rx="8" fill="${c1}"/><rect x="32" y="40" width="128" height="32" rx="5" fill="none" stroke="#FFFFFF" stroke-opacity="0.45" stroke-width="2"/>`
      : slug === 'bookmark-red'
        ? `<path d="M36 14 L92 14 L92 114 L64 90 L36 114 Z" fill="${c1}"/><path d="M44 22 L84 22 L84 96 L64 78 L44 96 Z" fill="none" stroke="#FFFFFF" stroke-opacity="0.4" stroke-width="3"/>`
        : slug === 'tag-kraft'
          ? `<path d="M22 44 L48 24 L158 24 Q168 24 168 34 L168 82 Q168 92 158 92 L48 92 L22 72 Z" fill="${c1}" stroke="${c2}" stroke-width="4"/><circle cx="48" cy="58" r="8" fill="#FFFFFF" stroke="${c2}" stroke-width="3"/>`
          : `<path d="M18 18 L110 18 L110 86 L86 110 L18 110 Z" fill="${c1}"/><polygon points="86,110 86,86 110,86" fill="${c2}"/>`;
    const vb = slug.startsWith('ribbon-') || slug === 'tag-kraft' ? '0 0 192 116' : '0 0 128 128';
    items.push({
      id: `sig-${slug}`,
      ext: 'svg',
      category: 'stationery',
      style: 'sticker',
      recolorable: false,
      koName: ko,
      enName: en,
      tags: ['리본', '라벨', '배너', '제목', '메모지', '책갈피'],
      data: makeSvg(vb, body, 160),
    });
  });

  return items;
}

function buildHandDrawnItems() {
  const paths = [
    ['brush-underline-1', '형광펜 밑줄', 'highlighter underline', '0 0 192 48', `<path d="M12 28 Q64 16 116 25 T180 22" fill="none" stroke="currentColor" stroke-width="14" stroke-linecap="round" stroke-opacity="0.85"/>`, true],
    ['brush-double-line', '두줄 강조 밑줄', 'double highlight underline', '0 0 192 56', `<path d="M14 22 Q96 14 178 22 M20 40 Q100 32 172 40" fill="none" stroke="currentColor" stroke-width="7" stroke-linecap="round"/>`, true],
    ['brush-wave', '물결 밑줄', 'wavy underline', '0 0 192 48', `<path d="M12 26 Q32 10 52 26 T92 26 T132 26 T172 26" fill="none" stroke="currentColor" stroke-width="8" stroke-linecap="round"/>`, true],
    ['brush-circle', '손그림 동그라미', 'hand drawn circle highlight', '0 0 140 140', `<path d="M68 18 C108 16 126 48 122 76 C118 108 86 126 52 120 C20 114 12 74 24 44 C34 22 64 14 92 24" fill="none" stroke="currentColor" stroke-width="9" stroke-linecap="round"/>`, true],
    ['brush-oval', '손그림 타원 강조', 'hand drawn oval', '0 0 192 100', `<path d="M24 52 C20 26 62 16 102 18 C148 20 176 38 172 60 C168 82 124 90 78 86 C36 82 18 68 28 46" fill="none" stroke="currentColor" stroke-width="8" stroke-linecap="round"/>`, true],
    ['brush-swash', '붓터치 하이라이트', 'brush stroke highlight', '0 0 192 64', `<path d="M16 36 C56 22 132 20 176 30 C140 44 68 48 20 42 Z" fill="currentColor" fill-opacity="0.72"/>`, true],
    ['brush-arrow-curve', '곡선 손그림 화살표', 'curved hand arrow', '0 0 128 128', `<path d="M20 94 Q42 30 104 34" fill="none" stroke="currentColor" stroke-width="8" stroke-linecap="round"/><path d="M84 18 L108 35 L86 52" fill="none" stroke="currentColor" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"/>`, true],
    ['brush-arrow-loop', '루프 화살표', 'loop arrow', '0 0 128 128', `<path d="M22 92 C48 92 68 72 68 50 C68 30 46 28 42 46 C38 66 74 78 106 42" fill="none" stroke="currentColor" stroke-width="7" stroke-linecap="round"/><path d="M86 38 L108 40 L102 62" fill="none" stroke="currentColor" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>`, true],
    ['brush-arrow-down', '아래 지시 화살표', 'down pointer arrow', '0 0 128 128', `<path d="M64 16 Q60 56 64 104" fill="none" stroke="currentColor" stroke-width="9" stroke-linecap="round"/><path d="M40 82 L64 108 L88 82" fill="none" stroke="currentColor" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>`, true],
    ['brush-bracket-l', '왼쪽 손그림 중괄호', 'left curly brace', '0 0 64 140', `<path d="M48 16 C28 16 28 38 28 54 C28 66 16 70 12 70 C16 70 28 74 28 86 C28 102 28 124 48 124" fill="none" stroke="currentColor" stroke-width="8" stroke-linecap="round"/>`, true],
    ['brush-bracket-r', '오른쪽 손그림 중괄호', 'right curly brace', '0 0 64 140', `<path d="M16 16 C36 16 36 38 36 54 C36 66 48 70 52 70 C48 70 36 74 36 86 C36 102 36 124 16 124" fill="none" stroke="currentColor" stroke-width="8" stroke-linecap="round"/>`, true],
    ['brush-star', '손그림 별', 'hand drawn star', '0 0 128 128', `<path d="M64 16 L76 48 L112 50 L84 72 L94 108 L64 88 L34 108 L44 72 L16 50 L52 48 Z" fill="none" stroke="currentColor" stroke-width="8" stroke-linejoin="round" stroke-linecap="round"/>`, true],
    ['brush-heart', '손그림 하트', 'hand drawn heart', '0 0 128 128', `<path d="M64 106 C30 82 16 62 18 42 C20 24 40 18 54 30 C59 35 62 40 64 44 C66 40 69 35 74 30 C88 18 108 24 110 42 C112 62 98 82 64 106Z" fill="none" stroke="currentColor" stroke-width="8" stroke-linejoin="round" stroke-linecap="round"/>`, true],
    ['brush-check', '손그림 체크', 'hand drawn checkmark', '0 0 128 128', `<path d="M22 68 L50 96 L108 32" fill="none" stroke="currentColor" stroke-width="13" stroke-linecap="round" stroke-linejoin="round"/>`, true],
    ['brush-cross', '손그림 엑스', 'hand drawn cross mark', '0 0 128 128', `<path d="M26 28 L102 100 M102 28 L26 100" fill="none" stroke="currentColor" stroke-width="12" stroke-linecap="round"/>`, true],
    ['brush-bang', '느낌표 강조', 'exclamation burst', '0 0 128 128', `<path d="M64 20 L64 76" stroke="currentColor" stroke-width="14" stroke-linecap="round"/><circle cx="64" cy="102" r="9" fill="currentColor"/>`, true],
    ['brush-question', '물음표 강조', 'question mark hand drawn', '0 0 128 128', `<path d="M40 44 C40 24 88 22 88 46 C88 64 64 64 64 80" fill="none" stroke="currentColor" stroke-width="13" stroke-linecap="round"/><circle cx="64" cy="102" r="9" fill="currentColor"/>`, true],
    ['brush-burst', '집중선 폭발', 'comic burst lines', '0 0 128 128', `<g stroke="currentColor" stroke-width="7" stroke-linecap="round"><line x1="64" y1="12" x2="64" y2="30"/><line x1="28" y1="26" x2="40" y2="40"/><line x1="100" y1="26" x2="88" y2="40"/><line x1="14" y1="64" x2="32" y2="64"/><line x1="114" y1="64" x2="96" y2="64"/><line x1="28" y1="102" x2="40" y2="88"/><line x1="100" y1="102" x2="88" y2="88"/></g>`, true],
    ['brush-divider', '장식 구분선', 'ornament divider', '0 0 192 48', `<line x1="14" y1="24" x2="76" y2="24" stroke="currentColor" stroke-width="5" stroke-linecap="round"/><polygon points="96,10 110,24 96,38 82,24" fill="currentColor"/><line x1="116" y1="24" x2="178" y2="24" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>`, true],
    ['brush-tag-frame', '손그림 강조 박스', 'sketch highlight frame', '0 0 160 112', `<path d="M16 20 L144 16 L140 94 L18 98 Z" fill="none" stroke="currentColor" stroke-width="7" stroke-linejoin="round" stroke-linecap="round"/>`, true],
  ];
  return paths.map(([slug, ko, en, vb, body, rec]) => ({
    id: `sig-${slug}`,
    ext: 'svg',
    category: 'arrows',
    style: 'hand-drawn',
    recolorable: Boolean(rec),
    koName: ko,
    enName: en,
    tags: ['형광펜', '브러시', '손그림', '강조', '판서', '밑줄', '화살표'],
    data: makeSvg(vb, body, 144),
  }));
}

function buildMascotItems() {
  const mascots = [
    ['mascot-chalkboard', '웃는 미니 칠판', 'happy mini chalkboard', `<rect x="14" y="22" width="100" height="72" rx="12" fill="#166534" stroke="#B45309" stroke-width="8"/><circle cx="48" cy="54" r="5" fill="#FFFFFF"/><circle cx="80" cy="54" r="5" fill="#FFFFFF"/><path d="M52 68 Q64 78 76 68" fill="none" stroke="#FFFFFF" stroke-width="4" stroke-linecap="round"/><rect x="44" y="84" width="22" height="7" rx="2" fill="#FEF08A"/>`],
    ['mascot-pencil', '씩씩한 연필 친구', 'cheerful pencil character', `<rect x="44" y="28" width="40" height="64" rx="4" fill="#FBBF24"/><rect x="44" y="18" width="40" height="14" rx="5" fill="#F472B6"/><polygon points="44,92 84,92 64,116" fill="#FDE68A"/><polygon points="58,107 70,107 64,116" fill="#1E293B"/><circle cx="56" cy="54" r="4" fill="#1E293B"/><circle cx="72" cy="54" r="4" fill="#1E293B"/><path d="M56 66 Q64 74 72 66" fill="none" stroke="#1E293B" stroke-width="3.5" stroke-linecap="round"/>`],
    ['mascot-star', '응원하는 별님', 'cheering star sticker', `<path d="M64 14 L78 46 L114 49 L86 72 L96 108 L64 88 L32 108 L42 72 L14 49 L50 46 Z" fill="#FACC15" stroke="#D97706" stroke-width="4" stroke-linejoin="round"/><circle cx="54" cy="60" r="4.5" fill="#1E293B"/><circle cx="74" cy="60" r="4.5" fill="#1E293B"/><path d="M56 72 Q64 80 72 72" fill="none" stroke="#1E293B" stroke-width="3.5" stroke-linecap="round"/>`],
    ['mascot-bulb', '반짝 아이디어 전구', 'bright idea lightbulb character', `<path d="M64 16 C40 16 28 34 28 54 C28 69 40 78 46 88 L82 88 C88 78 100 69 100 54 C100 34 88 16 64 16 Z" fill="#FEF08A" stroke="#F59E0B" stroke-width="5"/><rect x="48" y="88" width="32" height="12" rx="4" fill="#94A3B8"/><rect x="52" y="102" width="24" height="8" rx="4" fill="#64748B"/><circle cx="54" cy="54" r="4" fill="#1E293B"/><circle cx="74" cy="54" r="4" fill="#1E293B"/><path d="M56 66 Q64 73 72 66" fill="none" stroke="#1E293B" stroke-width="3.5" stroke-linecap="round"/>`],
    ['mascot-book', '펼친 책 친구', 'friendly open book', `<path d="M16 32 Q40 24 64 34 Q88 24 112 32 L112 96 Q88 88 64 98 Q40 88 16 96 Z" fill="#EFF6FF" stroke="#3B82F6" stroke-width="5" stroke-linejoin="round"/><line x1="64" y1="34" x2="64" y2="98" stroke="#3B82F6" stroke-width="4"/><circle cx="42" cy="58" r="3.5" fill="#1E293B"/><circle cx="86" cy="58" r="3.5" fill="#1E293B"/><path d="M54 70 Q64 78 74 70" fill="none" stroke="#1E293B" stroke-width="3" stroke-linecap="round"/>`],
    ['mascot-owl', '지혜 부엉이 선생님', 'wise owl teacher', `<ellipse cx="64" cy="70" rx="40" ry="42" fill="#8B5CF6"/><circle cx="48" cy="58" r="14" fill="#FFFFFF"/><circle cx="80" cy="58" r="14" fill="#FFFFFF"/><circle cx="50" cy="58" r="6" fill="#1E293B"/><circle cx="78" cy="58" r="6" fill="#1E293B"/><polygon points="58,68 70,68 64,79" fill="#F59E0B"/><polygon points="22,30 64,16 106,30 64,44" fill="#1E293B"/>`],
    ['mascot-sprout', '자라는 새싹', 'growing green sprout', `<path d="M64 104 L64 46" stroke="#16A34A" stroke-width="8" stroke-linecap="round"/><path d="M64 56 C40 52 24 36 28 20 C48 20 62 34 64 56 Z" fill="#4ADE80" stroke="#16A34A" stroke-width="4"/><path d="M64 66 C88 62 104 46 100 30 C80 30 66 44 64 66 Z" fill="#86EFAC" stroke="#16A34A" stroke-width="4"/><ellipse cx="64" cy="108" rx="28" ry="8" fill="#A16207"/>`],
    ['mascot-trophy', '황금 트로피 스티커', 'golden trophy sticker', `<path d="M36 24 L92 24 L86 64 C84 78 74 86 64 86 C54 86 44 78 42 64 Z" fill="#FACC15" stroke="#CA8A04" stroke-width="5"/><path d="M36 32 C18 32 18 58 38 60" fill="none" stroke="#CA8A04" stroke-width="6"/><path d="M92 32 C110 32 110 58 90 60" fill="none" stroke="#CA8A04" stroke-width="6"/><rect x="56" y="86" width="16" height="14" fill="#CA8A04"/><rect x="42" y="100" width="44" height="12" rx="4" fill="#92400E"/>`],
  ];
  return mascots.map(([slug, ko, en, body]) => ({
    id: `sig-${slug}`,
    ext: 'svg',
    category: 'characters',
    style: 'sticker',
    recolorable: false,
    koName: ko,
    enName: en,
    tags: ['마스코트', '캐릭터', '귀여움', '수업', '스티커', '교실'],
    data: makeSvg('0 0 128 128', body),
  }));
}

function buildKoreanStamps(tmpDir) {
  // SVG <text>는 빌드 타임에만 Resvg + 내장 폰트로 래스터화하고 .pak에는 순수 256x256 투명 WebP만 넣는다.
  const stamps = [
    ['stamp-goodjob', '참 잘했어요', 'good job stamp', '참 잘했어요!', '#16A34A', '#DCFCE7', 'circle', ['도장', '칭찬', '최고']],
    ['stamp-core', '핵심', 'core point stamp', '핵심', '#DC2626', '#FEE2E2', 'badge', ['핵심', '요점', '중요']],
    ['stamp-exam', '시험 출제', 'exam question stamp', '시험 출제', '#E11D48', '#FFE4E6', 'rect', ['시험', '출제', '평가']],
    ['stamp-homework', '숙제', 'homework stamp', '숙제', '#2563EB', '#DBEAFE', 'rect', ['과제', '숙제', '프린트']],
    ['stamp-caution', '주의', 'caution stamp', '주의!', '#EA580C', '#FFEDD5', 'badge', ['경고', '조심', '유의']],
    ['stamp-question', '질문', 'question stamp', '질문', '#7C3AED', '#EDE9FE', 'circle', ['질문', '물음', '문의']],
    ['stamp-review', '복습', 'review stamp', '복습', '#0D9488', '#CCFBF1', 'rect', ['복습', '회독', '정리']],
    ['stamp-memorize', '암기', 'memorize stamp', '암기', '#4F46E5', '#E0E7FF', 'rect', ['암기', '외우기', '필수']],
    ['stamp-important', '중요', 'important stamp', '중요 ★', '#DC2626', '#FEF2F2', 'badge', ['중요', '별표', '강조']],
    ['stamp-correct', '정답', 'correct answer stamp', '정답 ○', '#16A34A', '#DCFCE7', 'circle', ['정답', '맞음', '확인']],
    ['stamp-wrong', '오답', 'wrong answer stamp', '오답 ×', '#B91C1C', '#FEE2E2', 'circle', ['오답', '틀림', '체크']],
    ['stamp-tip', '팁', 'tip stamp', 'TIP', '#D97706', '#FEF3C7', 'badge', ['팁', '힌트', '꿀팁']],
    ['stamp-example', '예시', 'example stamp', '예시', '#0284C7', '#E0F2FE', 'rect', ['예시', '사례', '보기']],
    ['stamp-compare', '비교', 'compare stamp', '비교', '#9333EA', '#F3E8FF', 'rect', ['비교', '대조', '차이']],
    ['stamp-summary', '요약', 'summary stamp', '요약', '#0F766E', '#CCFBF1', 'rect', ['요약', '정리', '압축']],
    ['stamp-conclusion', '결론', 'conclusion stamp', '결론', '#1D4ED8', '#DBEAFE', 'badge', ['결론', '마무리', '핵심']],
    ['stamp-wait', '잠깐', 'hold on stamp', '잠깐!', '#EA580C', '#FFEDD5', 'circle', ['잠깐', '멈춤', '확인']],
    ['stamp-extra', '보충', 'supplement stamp', '보충', '#0369A1', '#E0F2FE', 'rect', ['보충', '설명', '추가']],
    ['stamp-advanced', '심화', 'advanced stamp', '심화', '#6D28D9', '#EDE9FE', 'badge', ['심화', '응용', '고급']],
    ['stamp-notes', '필기', 'take notes stamp', '필기 ✎', '#059669', '#D1FAE5', 'rect', ['필기', '공책', '메모']],
    ['stamp-done', '완료', 'done stamp', '완료 ✓', '#15803D', '#DCFCE7', 'rect', ['완료', '끝', '달성']],
    ['stamp-check', '확인', 'checked stamp', '확인', '#2563EB', '#DBEAFE', 'circle', ['확인', '검토', '체크']],
    ['stamp-present', '발표', 'presentation stamp', '발표', '#BE185D', '#FCE7F3', 'badge', ['발표', '스피치', '토론']],
    ['stamp-group', '모둠', 'group activity stamp', '모둠', '#0891B2', '#CFFAFE', 'rect', ['모둠', '협동', '조별']],
    ['stamp-break', '쉬는 시간', 'break time stamp', '쉬는 시간', '#65A30D', '#ECFCCB', 'badge', ['쉬는시간', '휴식', '타이머']],
  ];

  const fontFiles = [FONT_PAPERLOGY, FONT_FREESENTATION].filter((f) => fs.existsSync(f));
  return stamps.map(([slug, ko, en, label, fg, bg, shape, tags]) => {
    const fontSize = label.length <= 2 ? 64 : label.length <= 4 ? 46 : 36;
    const frame = shape === 'circle'
      ? `<circle cx="128" cy="128" r="108" fill="${bg}" stroke="${fg}" stroke-width="11"/><circle cx="128" cy="128" r="95" fill="none" stroke="${fg}" stroke-opacity="0.38" stroke-width="3" stroke-dasharray="8 6"/>`
      : shape === 'badge'
        ? `<g transform="rotate(-7 128 128)"><rect x="16" y="54" width="224" height="148" rx="34" fill="${bg}" stroke="${fg}" stroke-width="11"/><rect x="28" y="66" width="200" height="124" rx="24" fill="none" stroke="${fg}" stroke-opacity="0.35" stroke-width="3"/></g>`
        : `<g transform="rotate(-5 128 128)"><rect x="18" y="60" width="220" height="136" rx="20" fill="${bg}" stroke="${fg}" stroke-width="11"/><rect x="30" y="72" width="196" height="112" rx="12" fill="none" stroke="${fg}" stroke-opacity="0.35" stroke-width="3"/></g>`;
    const textTransform = shape === 'circle' ? '' : shape === 'badge' ? ' transform="rotate(-7 128 128)"' : ' transform="rotate(-5 128 128)"';
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">${frame}<text x="128" y="132" text-anchor="middle" dominant-baseline="central" font-family="Paperlogy, Freesentation, sans-serif" font-weight="600" font-size="${fontSize}" fill="${fg}"${textTransform}>${label}</text></svg>`;
    const resvg = new Resvg(svg, {
      fitTo: { mode: 'width', value: 256 },
      background: 'rgba(0, 0, 0, 0)',
      font: {
        fontFiles,
        loadSystemFonts: false,
        defaultFontFamily: 'Paperlogy',
      },
    });
    const pngData = resvg.render().asPng();
    const pngPath = path.join(tmpDir, `${slug}.png`);
    const webpPath = path.join(tmpDir, `${slug}.webp`);
    fs.writeFileSync(pngPath, pngData);
    execFileSync('cwebp', ['-quiet', '-q', '85', '-alpha_q', '95', pngPath, '-o', webpPath]);
    const webpBuf = fs.readFileSync(webpPath);
    fs.rmSync(pngPath, { force: true });
    fs.rmSync(webpPath, { force: true });
    return {
      id: `sig-${slug}`,
      ext: 'webp',
      category: 'stamps',
      style: 'stamp',
      recolorable: false,
      koName: `${ko} 도장`,
      enName: en,
      tags: ['수업도장', '스탬프', '강의', '교실', ...tags],
      dataBase64: webpBuf.toString('base64'),
    };
  });
}

export function generateSignaturePack(outDir = DEFAULT_OUT_DIR) {
  fs.mkdirSync(outDir, { recursive: true });
  const tmpDir = path.join(outDir, '_tmp');
  fs.mkdirSync(tmpDir, { recursive: true });

  const svgItems = [
    ...buildWatercolorItems(),
    ...buildStationeryItems(),
    ...buildHandDrawnItems(),
    ...buildMascotItems(),
  ];
  const webpItems = buildKoreanStamps(tmpDir);
  fs.rmSync(tmpDir, { recursive: true, force: true });

  const manifest = [];
  for (const it of svgItems) {
    const fileName = `${it.id}.svg`;
    fs.writeFileSync(path.join(outDir, fileName), it.data, 'utf8');
    const { data: _omit, ...meta } = it;
    manifest.push({ ...meta, file: fileName });
  }
  for (const it of webpItems) {
    const fileName = `${it.id}.webp`;
    fs.writeFileSync(path.join(outDir, fileName), Buffer.from(it.dataBase64, 'base64'));
    const { dataBase64: _omit, ...meta } = it;
    manifest.push({ ...meta, file: fileName });
  }
  fs.writeFileSync(path.join(outDir, 'manifest.json'), JSON.stringify(manifest, null, 2));
  return manifest;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) {
  const list = generateSignaturePack();
  console.log(`signature-pack generated: ${list.length} items (SVG=${list.filter((x) => x.ext === 'svg').length}, WebP=${list.filter((x) => x.ext === 'webp').length})`);
}
