import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import fontkit from '@pdf-lib/fontkit';
import { PDFDocument, PDFName, PDFPage } from 'pdf-lib';
import defaults from '../../../../../docs/shortcuts/defaults-v1.json' with { type: 'json' };
import {
  PAGE_SIZES,
  buildShortcutSheetModel,
  buildShortcutSheetPdf,
  exportShortcutSheetPdf,
  extractTextFragments,
  loadPdfAppIcon,
  loadPdfFonts,
  suggestedShortcutPdfName,
  localDateStamp,
} from './index.js';
import { assertTrueTypeBytes, isPngBytes } from './fonts.js';

const HERE = dirname(fileURLToPath(import.meta.url));

function withTimeout(promise, ms = 15000, label = 'async op') {
  let timer;
  const timeoutPromise = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new Error(`${label} 시간 초과 (${ms}ms)`)), ms);
    timer.unref?.();
  });
  return Promise.race([promise, timeoutPromise]).finally(() => {
    if (timer !== undefined) clearTimeout(timer);
  });
}

function buildShortcutsFromDefaults(osKey, overrides = {}) {
  const out = [];
  for (const [id, slot] of Object.entries(defaults.slots)) {
    const raw = slot[osKey];
    const combo = id in overrides ? overrides[id] : raw ?? '';
    const scope = slot.scope;
    const group =
      scope === 'capture'
        ? 'capture-mode'
        : scope === 'draw'
          ? 'draw-mode'
          : scope === 'zoom'
            ? 'zoom-mode'
            : ['region', 'window', 'record', 'last', 'active', 'delay'].includes(id)
              ? 'capture'
              : ['draw', 'zoom', 'board', 'topmost'].includes(id)
                ? 'tools'
                : 'quick';
    out.push({
      id,
      scope,
      group,
      label: id,
      combo: combo ?? '',
      later: id === 'timer',
      windowsOnly: slot.mac === null,
    });
  }
  return out;
}

test('PDF용 내장 글꼴 5종이 모두 TrueType(TTF)이며 fontkit TTFFont로 열리고 공식 아이콘 PNG가 로드된다', async () => {
  const fonts = await withTimeout(loadPdfFonts(), 15000, 'loadPdfFonts');
  const entries = Object.entries(fonts);
  assert.equal(entries.length, 5);
  for (const [role, bytes] of entries) {
    assertTrueTypeBytes(bytes, role);
    const fk = fontkit.create(bytes);
    assert.equal(fk.constructor.name, 'TTFFont', `${role}가 WOFF2 등 비TTF로 열림: ${fk.constructor.name}`);
    assert.ok(fk.loca, `${role}에 loca 테이블이 없음`);
  }

  const iconBytes = await withTimeout(loadPdfAppIcon(), 15000, 'loadPdfAppIcon');
  assert.ok(iconBytes instanceof Uint8Array);
  assert.equal(isPngBytes(iconBytes), true, '공식 앱 아이콘이 유효한 PNG 시그니처가 아님');
});

test('PDF 바이트 헤더(%PDF-), A4 가로 크기, 글꼴 5종 및 공식 아이콘 PNG 임베딩을 검증한다', async () => {
  const shortcuts = buildShortcutsFromDefaults('mac', {
    record: 'Option+R',
    board: 'Option+B',
    'd-spot': 'F',
    delay: '',
  });
  const bytes = await withTimeout(
    buildShortcutSheetPdf({
      shortcuts,
      lang: 'ko',
      os: 'macos',
      date: '2026-12-15',
      version: '2.0.10',
    }),
    15000,
    'buildShortcutSheetPdf(mac/ko)',
  );

  assert.ok(bytes instanceof Uint8Array);
  const header = new TextDecoder().decode(bytes.subarray(0, 5));
  assert.equal(header, '%PDF-');

  const doc = await withTimeout(PDFDocument.load(bytes), 15000, 'PDFDocument.load(mac/ko)');
  assert.equal(doc.getPageCount(), 1);
  const page = doc.getPage(0);
  const { width, height } = page.getSize();
  assert.ok(Math.abs(width - PAGE_SIZES.A4.width) < 0.5, `A4 가로 폭 불일치: ${width}`);
  assert.ok(Math.abs(height - PAGE_SIZES.A4.height) < 0.5, `A4 가로 높이 불일치: ${height}`);

  let fontFileCount = 0;
  let imageCount = 0;
  for (const [, obj] of doc.context.enumerateIndirectObjects()) {
    if (obj?.dict?.get?.(PDFName.of('FontFile2'))) {
      fontFileCount += 1;
    }
    if (obj?.dict?.get?.(PDFName.of('Subtype')) === PDFName.of('Image')) {
      imageCount += 1;
    }
  }
  assert.ok(fontFileCount >= 5, `임베딩된 TTF 글꼴 수 부족: ${fontFileCount}`);
  assert.ok(imageCount >= 1, '공식 앱 아이콘 PNG Image XObject가 임베딩되지 않음');
});

test('영어 + 미국 지역이면 Letter 가로 용지를 사용한다', async () => {
  const shortcuts = buildShortcutsFromDefaults('win');
  const bytes = await withTimeout(
    buildShortcutSheetPdf({
      shortcuts,
      lang: 'en',
      os: 'windows',
      region: 'US',
      date: '2026-12-15',
      version: '2.0.10',
    }),
    15000,
    'buildShortcutSheetPdf(win/en/US)',
  );

  const doc = await withTimeout(PDFDocument.load(bytes), 15000, 'PDFDocument.load(win/en/US)');
  assert.equal(doc.getPageCount(), 1);
  const { width, height } = doc.getPage(0).getSize();
  assert.ok(Math.abs(width - PAGE_SIZES.LETTER.width) < 0.5);
  assert.ok(Math.abs(height - PAGE_SIZES.LETTER.height) < 0.5);
});

test('레이아웃 모델: 현재 값 반영·비운 칸 제외·OS 분리·영어 판 한글 0건·신규 통합 기능 검증', () => {
  const macShortcuts = buildShortcutsFromDefaults('mac', {
    record: 'Option+R',
    delay: '',
  });
  const winShortcuts = buildShortcutsFromDefaults('win', {
    record: 'Alt+R',
    delay: '',
  });

  // 1) macOS (ko & en)
  for (const lang of ['ko', 'en']) {
    const model = buildShortcutSheetModel({
      shortcuts: macShortcuts,
      lang,
      os: 'macos',
      date: '2026-12-15',
      version: '2.0.10',
    });
    const frags = extractTextFragments(model);
    const joined = frags.join('\n');

    const recordHero = model.hero.find((h) => h.id === 'record');
    assert.deepEqual(recordHero?.tokens, ['⌥', 'R']);
    assert.equal(recordHero?.modified, true);

    // 비운 칸(delay) 제외
    const rail01 = model.rail.find((s) => s.id === 'rail-capture');
    assert.equal(rail01?.minorChips.some((c) => c.id === 'delay'), false);

    // macOS에서 topmost(창 맨 위) 제외
    const rail03 = model.rail.find((s) => s.id === 'rail-window');
    assert.equal(rail03?.rows.some((r) => r.id === 'topmost'), false);

    // 좌측 6대 핵심 및 타이머·보관함·스티커(d-element) 정식 통합 확인
    const starIds = model.rail.flatMap((s) => s.rows).filter((r) => r.tier === 'star').map((r) => r.id);
    assert.deepEqual(starIds, ['region', 'window', 'draw', 'zoom', 'clipboardVault', 'pin']);
    assert.equal(model.rail.flatMap((s) => s.rows).some((r) => r.id === 'timer'), true);
    const paletteCell = model.matrix.find((c) => c.id === 'drawPalette');
    assert.equal(paletteCell?.shapes?.length, 6);
    assert.equal(paletteCell?.shapes?.some((sh) => sh.id === 'd-element'), true);

    // 맥 판에 Ctrl / Alt / Win 문자열 없음
    assert.equal(/\b(Ctrl|Alt|Win)\b/.test(joined), false, `macOS(${lang})에 Windows 키 남음:\n${joined}`);
    if (lang === 'en') {
      assert.equal(/[가-힣ㄱ-ㅎㅏ-ㅣ]/.test(joined), false, `영어(mac) 판에 한글 남음:\n${joined}`);
    }
  }

  // 2) Windows (ko & en)
  for (const lang of ['ko', 'en']) {
    const model = buildShortcutSheetModel({
      shortcuts: winShortcuts,
      lang,
      os: 'windows',
      date: '2026-12-15',
      version: '2.0.10',
    });
    const frags = extractTextFragments(model);
    const joined = frags.join('\n');

    const recordHero = model.hero.find((h) => h.id === 'record');
    assert.deepEqual(recordHero?.tokens, ['Alt', 'R']);
    assert.equal(recordHero?.modified, true);

    // Windows 판에 맥 기호 없음
    assert.equal(/[⌘⌥⇧⌃]/.test(joined), false, `Windows(${lang})에 맥 기호 남음:\n${joined}`);
    if (lang === 'en') {
      assert.equal(/[가-힣ㄱ-ㅎㅏ-ㅣ]/.test(joined), false, `영어(win) 판에 한글 남음:\n${joined}`);
    }
  }
});

test('항목이 많아 넘치면 묶음 중간에서 자르지 않고 2쪽으로 보낸다', async () => {
  const base = buildShortcutsFromDefaults('mac');
  const extras = Array.from({ length: 18 }, (_, i) => ({
    id: `custom-${i + 1}`,
    scope: 'custom',
    group: i < 9 ? 'extra-a' : 'extra-b',
    groupTitle: i < 9 ? '추가 묶음 A' : '추가 묶음 B',
    label: `사용자 동작 ${i + 1}`,
    combo: `Option+${(i % 9) + 1}`,
  }));

  const model = buildShortcutSheetModel({
    shortcuts: [...base, ...extras],
    lang: 'ko',
    os: 'macos',
    date: '2026-12-15',
    version: '2.0.10',
  });

  assert.equal(model.pages.length, 2);
  assert.equal(model.pages[0].kind, 'main');
  assert.equal(model.pages[1].kind, 'extra');
  const page2Ids = new Set(model.pages[1].columns.flat().map((s) => s.id));
  assert.equal(page2Ids.has('custom-extra-a'), true);
  assert.equal(page2Ids.has('custom-extra-b'), true);

  const bytes = await withTimeout(
    buildShortcutSheetPdf({
      shortcuts: [...base, ...extras],
      lang: 'ko',
      os: 'macos',
      date: '2026-12-15',
      version: '2.0.10',
    }),
    15000,
    'buildShortcutSheetPdf(2pages)',
  );
  const doc = await withTimeout(PDFDocument.load(bytes), 15000, 'PDFDocument.load(2pages)');
  assert.equal(doc.getPageCount(), 2);
});

test('제안 파일명은 언어와 날짜 규칙을 따른다', () => {
  assert.equal(suggestedShortcutPdfName('ko', '2026-12-15'), '슉쇽-단축키-2026-12-15.pdf');
  assert.equal(suggestedShortcutPdfName('en', '2026-12-15'), 'shookshok-shortcuts-2026-12-15.pdf');
});

test('exportShortcutSheetPdf는 client.savePdf에 PDF 바이트와 언어별 파일명을 전달한다', async () => {
  const calls = [];
  const fakeClient = {
    async savePdf(bytes, name) {
      calls.push({ bytes, name });
      return true;
    },
  };
  const shortcuts = buildShortcutsFromDefaults('win');
  const res = await withTimeout(
    exportShortcutSheetPdf(fakeClient, {
      shortcuts,
      lang: 'en',
      os: 'windows',
      date: '2026-12-15',
      version: '2.0.10',
    }),
    15000,
    'exportShortcutSheetPdf',
  );
  assert.deepEqual(res, { ok: true, name: 'shookshok-shortcuts-2026-12-15.pdf' });
  assert.equal(calls.length, 1);
  assert.equal(calls[0].name, 'shookshok-shortcuts-2026-12-15.pdf');
  assert.ok(calls[0].bytes instanceof Uint8Array);
  assert.equal(new TextDecoder().decode(calls[0].bytes.subarray(0, 5)), '%PDF-');
});

test('download.js는 번들 예산 격리를 위해 layoutModel.js를 정적 import하지 않는다', () => {
  const src = readFileSync(join(HERE, 'download.js'), 'utf8');
  assert.equal(src.includes('./layoutModel.js'), false, 'download.js가 layoutModel.js를 정적 import하면 설정·섬 번들이 커짐');
  assert.equal(src.includes('./dateStamp.js'), true);
  assert.equal(src.includes("import('./renderPdf.js')"), true);
});

test('PDF 날짜는 이 컴퓨터 시간대의 오늘(세계 표준시 아님)', () => {
  assert.equal(localDateStamp(new Date(2026, 10, 28, 0, 30)), '2026-11-28');
  assert.equal(localDateStamp(new Date(2026, 0, 5, 23, 59)), '2026-01-05');
});

test('기본 8개 조합({win,mac}×{ko,en}×{A4,US Letter}) 모두 1쪽에 수납되고 신규 통합 슬롯 커스터마이징이 반영된다', async () => {
  for (const os of /** @type {const} */ (['windows', 'macos'])) {
    const osKey = os === 'macos' ? 'mac' : 'win';
    const shortcuts = buildShortcutsFromDefaults(osKey);
    for (const lang of /** @type {const} */ (['ko', 'en'])) {
      for (const region of ['KR', 'US']) {
        const model = buildShortcutSheetModel({
          shortcuts,
          lang,
          os,
          date: '2026-12-15',
          version: '2.0.10',
          region,
        });
        assert.equal(model.pages.length, 1, `${os}/${lang}/${region} 기본 1쪽 수납 실패`);
        const fragments = extractTextFragments(model).join(' ');
        assert.equal(fragments.includes('Ctrl') || fragments.includes('⌘'), true);
      }
    }
  }

  // 신규 통합 슬롯(c-pin·d-line·d-element·d-color-white·d-style·d-toolbar) 커스터마이징 반영 확인
  const customWin = buildShortcutsFromDefaults('win', {
    'c-pin': 'Alt+P',
    'd-line': 'L',
    'd-element': 'F8',
    'd-style': 'Ctrl+I',
    'd-toolbar': 'F9',
    'd-color-white': 'Shift+K',
  });
  const model = buildShortcutSheetModel({
    shortcuts: customWin,
    lang: 'ko',
    os: 'windows',
    date: '2026-12-15',
    version: '2.0.10',
  });
  assert.equal(model.pages.length, 1);
  const paletteCell = model.matrix.find((c) => c.id === 'drawPalette');
  assert.ok(paletteCell);
  assert.equal(paletteCell.colors.length, 8);
  assert.equal(paletteCell.shapes.length, 6);
  assert.deepEqual(paletteCell.colors.find((c) => c.id === 'd-color-white')?.tokens, ['Shift', 'K']);
  assert.equal(paletteCell.shapes.find((sh) => sh.id === 'd-line')?.modified, true);
  assert.equal(paletteCell.shapes.find((sh) => sh.id === 'd-element')?.modified, true);

  const captureCell = model.matrix.find((c) => c.id === 'captureScreen');
  assert.equal(captureCell?.rows.some((r) => r.id === 'c-pin' && r.modified), true);

  const bytes = await withTimeout(
    buildShortcutSheetPdf({ shortcuts: customWin, lang: 'ko', os: 'windows', date: '2026-12-15', version: '2.0.10' }),
    15000,
    'buildShortcutSheetPdf(custom-unified)',
  );
  const doc = await withTimeout(PDFDocument.load(bytes), 15000, 'PDFDocument.load(custom-unified)');
  assert.equal(doc.getPageCount(), 1);
});

test('macOS에서 표준 기능 키가 확정되면 PDF 팁에서 fn 주의 안내를 일반 팁으로 바꾼다', () => {
  const macShortcuts = buildShortcutsFromDefaults('mac');
  const unconfirmed = buildShortcutSheetModel({
    shortcuts: macShortcuts,
    lang: 'ko',
    os: 'macos',
    date: '2026-12-15',
    version: '2.0.10',
    fkeyStandardConfirmed: false,
  });
  assert.ok(unconfirmed.pages[0].tip?.includes('fn과 함께'), unconfirmed.pages[0].tip);

  const confirmed = buildShortcutSheetModel({
    shortcuts: macShortcuts,
    lang: 'ko',
    os: 'macos',
    date: '2026-12-15',
    version: '2.0.10',
    fkeyStandardConfirmed: true,
  });
  assert.equal(confirmed.pages[0].tip?.includes('fn과 함께'), false, confirmed.pages[0].tip);
});

test('핀 원본 복귀는 0 키로, macOS 캡처 1px 크기 조절은 ⌃(Control)+방향키로 표기한다', () => {
  for (const lang of /** @type {const} */ (['ko', 'en'])) {
    const macModel = buildShortcutSheetModel({
      shortcuts: buildShortcutsFromDefaults('mac'),
      lang,
      os: 'macos',
      date: '2026-12-15',
      version: '2.0.10',
    });
    const screenPin = macModel.matrix.find((c) => c.id === 'screenPin');
    const pinSizeRow = screenPin?.rows.find((r) => r.id === 'p-size');
    assert.ok(pinSizeRow, `${lang} screenPin p-size 행 누락`);
    assert.equal(pinSizeRow.tokens.includes('0'), true, `${lang} p-size는 0 키를 포함해야 함`);
    assert.equal(
      pinSizeRow.tokens.some((tok) => tok === '더블클릭' || tok === 'Dbl-click'),
      false,
      `${lang} p-size에 더블클릭이 들어가면 안 됨`,
    );

    const captureScreen = macModel.matrix.find((c) => c.id === 'captureScreen');
    const pxRow = captureScreen?.rows.find((r) => r.id === 'c-1px');
    assert.ok(pxRow, `${lang} captureScreen c-1px 행 누락`);
    assert.equal(pxRow.tokens.includes('⌃'), true, `${lang} macOS c-1px는 ⌃를 사용해야 함`);
    assert.equal(pxRow.tokens.includes('⌘'), false, `${lang} macOS c-1px에 ⌘가 들어가면 안 됨`);
  }
});

test('절 머리말·소제목의 키는 실제 단축키를 따른다(맞춤 타이머 키가 기본 Ctrl+3으로 찍히던 결함)', () => {
  const sections = (shortcuts) => {
    const model = buildShortcutSheetModel({ shortcuts, lang: 'ko', os: 'windows', date: '2026-12-16', version: '2.1.5' });
    const found = new Map();
    const walk = (o) => {
      if (!o || typeof o !== 'object') return;
      if (o.num && o.ctx !== undefined && !found.has(o.num)) found.set(o.num, o);
      for (const v of Object.values(o)) walk(v);
    };
    walk(model);
    return found;
  };
  const base = sections(buildShortcutsFromDefaults('win'));
  assert.equal(base.get('05').ctx, 'Ctrl+1 · Ctrl+4');
  assert.equal(base.get('08').ctx, 'Ctrl+3 · Alt+2');
  assert.match(base.get('08').subgroups[0].title, /\(Ctrl\+3\)$/);

  const custom = sections(buildShortcutsFromDefaults('win', { timer: 'Ctrl+Alt+5', pin: '' }));
  assert.equal(custom.get('08').ctx, 'Ctrl+Alt+5 · Alt+2');
  assert.match(custom.get('08').subgroups[0].title, /\(Ctrl\+Alt\+5\)$/);
  assert.equal(custom.get('09').ctx, '', '키를 비운 칸은 머리말에 키를 쓰지 않는다');
});

/** 1쪽에 그려진 글자 조각의 실제 자리(종이 좌표)를 모은다. 전체 축소 배율도 반영한다. */
async function collectTextBoxes(options) {
  const original = { drawText: PDFPage.prototype.drawText, pushOperators: PDFPage.prototype.pushOperators };
  const scales = new Map();
  const boxes = [];
  PDFPage.prototype.pushOperators = function (...ops) {
    for (const op of ops) {
      if (op.name === 'cm') scales.set(this, Number(op.args[0].toString()));
    }
    return original.pushOperators.apply(this, ops);
  };
  PDFPage.prototype.drawText = function (text, opt) {
    const k = scales.get(this) ?? 1;
    const { width, height } = this.getSize();
    boxes.push({
      page: this,
      text,
      x0: opt.x * k,
      x1: (opt.x + opt.font.widthOfTextAtSize(text, opt.size)) * k,
      y0: opt.y * k,
      y1: (opt.y + opt.size * 0.68) * k,
      size: opt.size * k,
      width,
      height,
    });
    return original.drawText.call(this, text, opt);
  };
  try {
    const bytes = await buildShortcutSheetPdf({ date: '2026-12-16', version: '2.1.5', ...options });
    const doc = await PDFDocument.load(bytes);
    return { boxes, pageCount: doc.getPageCount() };
  } finally {
    Object.assign(PDFPage.prototype, original);
  }
}

const LONG_SOME = {
  region: 'Ctrl+Alt+Shift+F1',
  record: 'Ctrl+Shift+Backspace',
  draw: 'Ctrl+Alt+Shift+Space',
  'd-red': 'Ctrl+Shift+R',
  'd-rect': 'Ctrl+Alt+Shift+2',
  'd-undo': 'Ctrl+Alt+Shift+Z',
  'd-restore': 'Ctrl+Alt+Shift+R',
  desktop: 'Ctrl+Shift+F5',
  scroll: 'Ctrl+Shift+F6',
};
const ALL_LONG = (combo) => Object.fromEntries(Object.keys(defaults.slots).map((id) => [id, combo]));

test('단축키가 길어져도 글자가 안쪽 여백을 넘거나 서로 겹치지 않고 한 장에 들어간다', async () => {
  const overridesByCase = {
    기본: {},
    '일부만 긴 조합': LONG_SOME,
    '모두 4키 조합': ALL_LONG('Ctrl+Alt+Shift+F12'),
    '모두 가장 긴 조합': ALL_LONG('Ctrl+Alt+Shift+Backspace'),
    '보조 칩만 5키 조합': { last: 'Ctrl+Alt+Shift+Win+ScrollLock', active: 'Ctrl+Alt+Shift+Win+Backspace', delay: 'Ctrl+Alt+Shift+Win+PrintScreen', restore: 'Ctrl+Alt+Shift+Win+Backspace', pause: 'Ctrl+Alt+Shift+Win+ScrollLock' },
  };
  // 종이 여백 28pt + 칸 안쪽 여백. 전체 축소 때 칸 안쪽 여백도 줄어드는 몫을 감안한다.
  const inset = 28 + 6;
  for (const os of /** @type {const} */ (['windows', 'macos'])) {
    for (const [lang, region] of [['ko', 'KR'], ['en', 'KR'], ['en', 'US']]) {
      for (const [name, overrides] of Object.entries(overridesByCase)) {
        const where = `${os}/${lang}/${region}/${name}`;
        const shortcuts = buildShortcutsFromDefaults(os === 'macos' ? 'mac' : 'win', overrides);
        const { boxes, pageCount } = await withTimeout(collectTextBoxes({ shortcuts, lang, os, region }), 15000, where);
        assert.equal(pageCount, 1, `${where}: 한 장을 넘음`);
        assert.ok(boxes.length > 150, `${where}: 글자 조각이 너무 적음(${boxes.length})`);
        for (const b of boxes) {
          assert.ok(
            b.x0 >= inset && b.x1 <= b.width - inset && b.y0 >= inset && b.y1 <= b.height - inset,
            `${where}: 여백을 넘은 글자 "${b.text}" (${b.x0.toFixed(1)}~${b.x1.toFixed(1)}, ${b.y0.toFixed(1)})`,
          );
          assert.ok(b.size >= 4.5, `${where}: 너무 작은 글자 "${b.text}" ${b.size.toFixed(1)}pt`);
        }
        for (let i = 0; i < boxes.length; i += 1) {
          for (let j = i + 1; j < boxes.length; j += 1) {
            const a = boxes[i];
            const b = boxes[j];
            const overlap = Math.min(a.x1, b.x1) - Math.max(a.x0, b.x0) > 0.4 && Math.min(a.y1, b.y1) - Math.max(a.y0, b.y0) > 0.4;
            assert.equal(overlap, false, `${where}: 글자 겹침 "${a.text}" ↔ "${b.text}"`);
          }
        }
        assert.equal(boxes.some((b) => b.text.includes('…')), false, `${where}: 이름이 잘림`);
      }
    }
  }
});

test('키 범위 안내(F1 – F3, Ctrl + 1–4)는 실제 단축키와 맞을 때만 나온다', () => {
  const formulas = (osKey, overrides) =>
    buildShortcutSheetModel({
      shortcuts: buildShortcutsFromDefaults(osKey, overrides),
      lang: 'ko',
      os: osKey === 'mac' ? 'macos' : 'windows',
    }).rail.map((s) => s.formula);
  // Windows 기본 빠른 캡처는 Ctrl+F1이라 F2가 비어 있다 — F1 – F3으로 쓰면 틀린 안내다. macOS 기본은 F1·F2·F3.
  assert.deepEqual(formulas('win'), ['', 'Ctrl + 1–4', 'Alt + 1–4']);
  assert.deepEqual(formulas('mac'), ['F1 – F3', '⌃ + 1–4', '⌥ + 2–4']);
  assert.equal(formulas('win', { window: 'F2' })[0], 'F1 – F3', 'Windows에서 빠른 캡처를 F2로 바꾸면 범위가 맞다');
  assert.equal(formulas('mac', { window: 'Cmd+F2' })[0], '', 'macOS에서 빠른 캡처에 보조 키를 붙이면 범위가 아니다');
  assert.equal(formulas('mac', { region: 'F3', record: 'F1' })[0], 'F1 – F3', '서로 바꿔도 쓰는 키는 F1~F3 그대로다');
  assert.equal(formulas('win', { region: 'Ctrl+F1', window: 'Ctrl+F2', record: 'Ctrl+F3' })[0], 'Ctrl + F1–F3');
  assert.deepEqual(formulas('win', { record: 'Ctrl+Shift+R', board: 'Ctrl+Shift+B', pin: 'F9' }), ['', '', '']);
  assert.deepEqual(formulas('win', { board: '' })[1], 'Ctrl + 1–3');
  assert.deepEqual(formulas('win', { timer: '' })[1], '', '중간 번호가 비면 범위로 쓰지 않는다');
});

test('기본 키가 없는 캡처 방식에 키를 주면 2쪽이 아니라 01 캡처 칸에 넣는다', () => {
  const model = buildShortcutSheetModel({
    shortcuts: buildShortcutsFromDefaults('win', { desktop: 'Ctrl+Shift+F5', scroll: 'Ctrl+Shift+F6' }),
    lang: 'ko',
    os: 'windows',
  });
  assert.equal(model.pages.length, 1);
  const added = model.rail[0].rows.filter((r) => ['desktop', 'scroll'].includes(r.id));
  assert.equal(added.length, 2);
  assert.equal(added.every((r) => r.modified), true, '직접 준 키는 "내가 바꾼 키"로 표시한다');
});

test('고정 항목 숨기기·보이기는 한 번만 나온다', () => {
  const model = buildShortcutSheetModel({ shortcuts: buildShortcutsFromDefaults('win'), lang: 'ko', os: 'windows' });
  const label = model.rail.flatMap((s) => s.rows).find((r) => r.id === 'pinToggle').label;
  assert.equal(extractTextFragments(model).filter((t) => t === label).length, 1);
});
