// PARAMETRIC_CATALOG 26종 항목의 서식·강조 드로어용 경량 SVG 미리보기 도형 데이터.
// CSS currentColor 기반으로 라이트/다크 테마에 자동 적응하며, 템플릿에서 선언적으로 렌더링한다.

/**
 * @typedef {{
 *   viewBox: string,
 *   w: number,
 *   h: number,
 *   rects?: Array<{ x: number, y: number, w: number, h: number, rx?: number, fillOpacity?: number, strokeWidth?: number, solid?: boolean }>,
 *   circles?: Array<{ cx: number, cy: number, r: number, fillOpacity?: number, strokeWidth?: number, solid?: boolean }>,
 *   paths?: Array<{ d: string, fillOpacity?: number, strokeWidth?: number, noStroke?: boolean }>,
 *   label?: { text: string, x: number, y: number, size: number } | null,
 * }} ParametricPreviewData
 */

/**
 * 파라메트릭 요소 메타데이터에 대응하는 미리보기 도형 명세를 반환한다.
 * @param {any} item
 * @returns {ParametricPreviewData}
 */
export function getParametricPreview(item) {
  const p = item?.params || {};
  const tpl = p.tpl || '';

  if (tpl === 'badge-num') {
    const labelText = p.format === 'hangul'
      ? '가'
      : p.format === 'alpha'
        ? 'A'
        : p.format === 'step'
          ? 'S1'
          : p.format === 'paren'
            ? '(1)'
            : p.format === 'bracket'
              ? '[1]'
              : p.format === 'zero2'
                ? '01'
                : '1';
    if (p.style === 'double') {
      return {
        viewBox: '0 0 32 32',
        w: 26,
        h: 26,
        circles: [
          { cx: 16, cy: 16, r: 12.5, fillOpacity: 0, strokeWidth: 2 },
          { cx: 16, cy: 16, r: 9, fillOpacity: 0, strokeWidth: 1.4 },
        ],
        label: { text: '1', x: 16, y: 20, size: 11 },
      };
    }
    if (p.style === 'ribbon') {
      return {
        viewBox: '0 0 36 28',
        w: 30,
        h: 24,
        paths: [{ d: 'M4 5 H32 L27 14 L32 23 H4 Z', fillOpacity: 0.16, strokeWidth: 1.8 }],
        label: { text: labelText, x: 15, y: 18, size: 10 },
      };
    }
    const rx = p.format === 'step' ? 10 : 12;
    return {
      viewBox: '0 0 36 32',
      w: 28,
      h: 24,
      rects: [{ x: 3, y: 4, w: 30, h: 24, rx, fillOpacity: 0.15, strokeWidth: 1.8 }],
      label: { text: labelText, x: 18, y: 20, size: 10.5 },
    };
  }

  if (tpl === 'stamp-mark') {
    return {
      viewBox: '0 0 32 32',
      w: 26,
      h: 26,
      circles: [{ cx: 16, cy: 16, r: 12, fillOpacity: 0.15, strokeWidth: 1.8 }],
      label: { text: p.symbol || '✔', x: 16, y: 21, size: 13 },
    };
  }

  if (tpl === 'speech-bubble') {
    const tail = p.tail === 'se' ? 'M20 21 L26 28 L25 21' : 'M11 21 L8 28 L16 21';
    return {
      viewBox: '0 0 36 32',
      w: 28,
      h: 24,
      rects: [{ x: 4, y: 4, w: 28, h: 17, rx: 6, fillOpacity: 0.13, strokeWidth: 1.7 }],
      paths: [{ d: tail, fillOpacity: 0.13, strokeWidth: 1.7 }],
      label: null,
    };
  }

  if (tpl === 'thought-bubble') {
    return {
      viewBox: '0 0 36 32',
      w: 28,
      h: 24,
      paths: [{ d: 'M11 20 H25 A5 5 0 0 0 26 10 A6 6 0 0 0 14 9 A5 5 0 0 0 11 20 Z', fillOpacity: 0.13, strokeWidth: 1.7 }],
      circles: [
        { cx: 10, cy: 24.5, r: 2, solid: true, strokeWidth: 0 },
        { cx: 6.5, cy: 28, r: 1.2, solid: true, strokeWidth: 0 },
      ],
      label: null,
    };
  }

  if (tpl === 'callout-box') {
    return {
      viewBox: '0 0 36 28',
      w: 30,
      h: 22,
      rects: [
        { x: 3, y: 4, w: 30, h: 20, rx: 4, fillOpacity: 0.1, strokeWidth: 1.6 },
        { x: 3, y: 4, w: 5, h: 20, rx: 2, solid: true, strokeWidth: 0 },
      ],
      paths: [{ d: 'M12 11 H28 M12 17 H24', fillOpacity: 0, strokeWidth: 1.6 }],
      label: null,
    };
  }

  if (tpl === 'sticky-note') {
    if (p.variant === 'tape') {
      return {
        viewBox: '0 0 32 32',
        w: 26,
        h: 26,
        rects: [
          { x: 6, y: 7, w: 20, h: 20, rx: 2, fillOpacity: 0.14, strokeWidth: 1.6 },
          { x: 11, y: 4, w: 10, h: 5, rx: 1, fillOpacity: 0.35, strokeWidth: 1.2 },
        ],
        label: null,
      };
    }
    return {
      viewBox: '0 0 32 32',
      w: 26,
      h: 26,
      paths: [
        { d: 'M6 5 H26 V21 L20 27 H6 Z', fillOpacity: 0.14, strokeWidth: 1.6 },
        { d: 'M20 27 V21 H26', fillOpacity: 0, strokeWidth: 1.4 },
      ],
      label: null,
    };
  }

  if (tpl === 'ribbon-banner') {
    return {
      viewBox: '0 0 36 28',
      w: 30,
      h: 22,
      paths: [{ d: 'M3 8 H9 L7 14 L9 20 H3 L6 14 Z M27 8 H33 L30 14 L33 20 H27 L29 14 Z', fillOpacity: 0.22, noStroke: true }],
      rects: [{ x: 8, y: 6, w: 20, h: 14, rx: 2, fillOpacity: 0.15, strokeWidth: 1.6 }],
      label: null,
    };
  }

  if (tpl === 'bracket') {
    return {
      viewBox: '0 0 28 32',
      w: 22,
      h: 26,
      paths: [{ d: 'M18 4 C13 4 13 9 13 13 C13 15 11 16 9 16 C11 16 13 17 13 19 C13 23 13 28 18 28', fillOpacity: 0, strokeWidth: 2.2 }],
      label: null,
    };
  }

  if (tpl === 'simple-table') {
    return {
      viewBox: '0 0 36 28',
      w: 30,
      h: 22,
      rects: [{ x: 4, y: 4, w: 28, h: 20, rx: 2, fillOpacity: 0, strokeWidth: 1.6 }],
      paths: [{ d: 'M4 11 H32 M4 18 H32 M13 4 V24 M23 4 V24', fillOpacity: 0, strokeWidth: 1.3 }],
      label: null,
    };
  }

  if (tpl === 'rough-shape') {
    if (p.shape === 'circle') {
      return {
        viewBox: '0 0 36 32',
        w: 28,
        h: 24,
        paths: [{ d: 'M18 5 C27 4.5 33 10 32.5 17 C32 24 25 27.5 17 27 C8 26.5 3.5 21 4.5 14 C5.5 7 12 4.5 20 5.5', fillOpacity: 0, strokeWidth: 2.1 }],
        label: null,
      };
    }
    if (p.shape === 'underline') {
      return {
        viewBox: '0 0 36 24',
        w: 30,
        h: 20,
        paths: [{ d: 'M3 9 Q18 6 33 9 M5 15 Q18 13 31 15', fillOpacity: 0, strokeWidth: 2.1 }],
        label: null,
      };
    }
    if (p.shape === 'arrow') {
      return {
        viewBox: '0 0 36 28',
        w: 30,
        h: 22,
        paths: [{ d: 'M4 16 Q18 12 30 14 M24 8 L31 14 L23 20', fillOpacity: 0, strokeWidth: 2.1 }],
        label: null,
      };
    }
    return {
      viewBox: '0 0 32 32',
      w: 26,
      h: 26,
      paths: [{ d: 'M16 4 L19.5 12 L28 12.8 L21.5 18.5 L23.5 27 L16 22.3 L8.5 27 L10.5 18.5 L4 12.8 L12.5 12 Z', fillOpacity: 0, strokeWidth: 1.9 }],
      label: null,
    };
  }

  return {
    viewBox: '0 0 28 28',
    w: 24,
    h: 24,
    rects: [{ x: 4, y: 4, w: 20, h: 20, rx: 4, fillOpacity: 0.15, strokeWidth: 1.8 }],
    label: null,
  };
}
