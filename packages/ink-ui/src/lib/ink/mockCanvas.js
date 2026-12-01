// 판서 soak 벤치(P0-1)용 모의 2D 컨텍스트·캔버스 — DOM·OffscreenCanvas 없이 canvasRender 호출 횟수를 계수한다.

/**
 * 호출 횟수를 기록하는 고속 모의 2D 컨텍스트.
 * Proxy를 쓰지 않고 직접 메서드를 정의해 벤치 자체 오버헤드를 최소화한다.
 */
export function createCountingCtx2D() {
  /** @type {Record<string, number>} */
  const counts = {
    beginPath: 0,
    closePath: 0,
    moveTo: 0,
    lineTo: 0,
    quadraticCurveTo: 0,
    ellipse: 0,
    arc: 0,
    roundRect: 0,
    stroke: 0,
    fill: 0,
    clearRect: 0,
    fillRect: 0,
    strokeRect: 0,
    fillText: 0,
    strokeText: 0,
    measureText: 0,
    setLineDash: 0,
    drawImage: 0,
    getImageData: 0,
    putImageData: 0,
    save: 0,
    restore: 0,
    setTransform: 0,
    translate: 0,
    rect: 0,
    clip: 0,
    createPattern: 0,
  };

  /** @type {any} */
  const ctx = {
    strokeStyle: '#000000',
    fillStyle: '#000000',
    lineWidth: 1,
    lineCap: 'round',
    lineJoin: 'round',
    globalAlpha: 1,
    globalCompositeOperation: 'source-over',
    font: '16px sans-serif',
    textBaseline: 'alphabetic',
    imageSmoothingEnabled: true,
    imageSmoothingQuality: 'high',
    beginPath() {
      counts.beginPath++;
    },
    closePath() {
      counts.closePath++;
    },
    moveTo() {
      counts.moveTo++;
    },
    lineTo() {
      counts.lineTo++;
    },
    quadraticCurveTo() {
      counts.quadraticCurveTo++;
    },
    ellipse() {
      counts.ellipse++;
    },
    arc() {
      counts.arc++;
    },
    roundRect() {
      counts.roundRect++;
    },
    stroke() {
      counts.stroke++;
    },
    fill() {
      counts.fill++;
    },
    clearRect() {
      counts.clearRect++;
    },
    fillRect() {
      counts.fillRect++;
    },
    strokeRect() {
      counts.strokeRect++;
    },
    fillText() {
      counts.fillText++;
    },
    strokeText() {
      counts.strokeText++;
    },
    /** @param {string} s */
    measureText(s) {
      counts.measureText++;
      return { width: String(s ?? '').length * 10 };
    },
    setLineDash() {
      counts.setLineDash++;
    },
    drawImage() {
      counts.drawImage++;
    },
    /** @param {number} _x @param {number} _y @param {number} w @param {number} h */
    getImageData(_x, _y, w, h) {
      counts.getImageData++;
      const len = Math.max(1, Math.round(w) * Math.round(h)) * 4;
      return { data: new Uint8ClampedArray(len), width: Math.round(w), height: Math.round(h) };
    },
    putImageData() {
      counts.putImageData++;
    },
    save() {
      counts.save++;
    },
    restore() {
      counts.restore++;
    },
    setTransform() {
      counts.setTransform++;
    },
    translate() {
      counts.translate++;
    },
    rect() {
      counts.rect++;
    },
    clip() {
      counts.clip++;
    },
    createPattern() {
      counts.createPattern++;
      return {};
    },
  };

  return {
    ctx,
    counts,
    reset() {
      for (const k of Object.keys(counts)) counts[k] = 0;
    },
    /** @returns {Record<string, number>} */
    snapshot() {
      return { ...counts };
    },
  };
}

/**
 * 모자이크 등 보조 캔버스 생성 요청용 모의 캔버스.
 * @param {number} w
 * @param {number} h
 */
export function createMockCanvas(w, h) {
  const holder = createCountingCtx2D();
  return {
    width: w,
    height: h,
    getContext() {
      return holder.ctx;
    },
    counts: holder.counts,
  };
}
