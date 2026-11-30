(() => {
const T = (window.ShookTimerV2 = window.ShookTimerV2 || {});
/**
 * 슉쇽(ShookShok) 타이머 v2 — 7종 시계 페이스 렌더러 레지스트리
 * - 수용 2종(개편): aperture(어퍼처), flip(스플릿 플립)
 * - 신규 5종: vernier(선형 버니어), swiss(스위스 아날로그), hourglass(모래시계), matrix(도트 매트릭스), chrono(스튜디오 크로노그래프)
 */

const {
  formatTime,
  sandFraction,
  sandHeights,
  pointAt,
  arcPath,
  sectorPath,
  pointerAngle,
  advanceAngle,
} = T;

const SVG_NS = 'http://www.w3.org/2000/svg';
const svgEl = (tag, attrs = {}) => {
  const el = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
};

const pad2 = (n) => String(Math.max(0, Math.floor(n))).padStart(2, '0');

/* ============================================================================
   1. 어퍼처 프리시전 (수용 1 — 개편)
   ============================================================================ */
function createApertureFace(stage, api) {
  stage.innerHTML = `
    <div class="dial-frame" data-role="apFrame">
      <div class="dial-well-plate"></div>
      <img class="dial-bezel-img" data-role="apImg" src="./assets/01-aperture-bezel-dark.png" alt="어퍼처 다이얼 베젤" />
      <svg class="dial-svg" viewBox="0 0 300 300" data-role="apSvg" aria-label="원형 다이얼"></svg>
      <div class="ap-dial-center" data-role="apReadoutHit" title="클릭하여 시간 입력">
        <div class="numeral-readout ap-digits">
          <span class="numeral-readout-glyph" data-role="apText">05:00</span>
        </div>
        <span class="ap-sub" data-role="apSub">남은 시간</span>
      </div>
    </div>
  `;

  const img = stage.querySelector('[data-role="apImg"]');
  const svg = stage.querySelector('[data-role="apSvg"]');
  const textEl = stage.querySelector('[data-role="apText"]');
  const subEl = stage.querySelector('[data-role="apSub"]');
  stage.querySelector('[data-role="apReadoutHit"]').addEventListener('click', (e) => {
    e.stopPropagation();
    api.openQuickInput();
  });

  const trackCircle = svgEl('circle', {
    cx: 150,
    cy: 150,
    r: 109,
    fill: 'none',
    stroke: 'currentColor',
    'stroke-opacity': '0.10',
    'stroke-width': 6,
  });
  const arc = svgEl('path', {
    fill: 'none',
    stroke: '#FF9F0A',
    'stroke-width': 6,
    'stroke-linecap': 'round',
  });
  const ticksG = svgEl('g');
  for (let i = 0; i < 60; i++) {
    const major = i % 5 === 0;
    const p1 = pointAt((i / 60) * 360, major ? 117 : 121, 150);
    const p2 = pointAt((i / 60) * 360, 126, 150);
    ticksG.appendChild(
      svgEl('line', {
        x1: p1.x.toFixed(2),
        y1: p1.y.toFixed(2),
        x2: p2.x.toFixed(2),
        y2: p2.y.toFixed(2),
        stroke: 'currentColor',
        'stroke-opacity': major ? '0.45' : '0.18',
        'stroke-width': major ? '1.8' : '1.1',
        'stroke-linecap': 'round',
      }),
    );
  }
  const knob = svgEl('circle', {
    cx: 150,
    cy: 41,
    r: 5.2,
    fill: '#FF9F0A',
    stroke: '#FFFFFF',
    'stroke-width': 1.8,
  });
  svg.append(trackCircle, ticksG, arc, knob);

  let drag = null;
  const toLocal = (e) => {
    const m = svg.getScreenCTM();
    return m ? new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse()) : null;
  };
  svg.addEventListener('pointerdown', (e) => {
    if (!api.canDragDial() || e.button !== 0) return;
    const p = toLocal(e);
    if (!p) return;
    const d = Math.hypot(p.x - 150, p.y - 150);
    if (d < 84 || d > 142) return;
    e.preventDefault();
    const pa = pointerAngle(p.x, p.y, 150);
    const curDeg = (api.getState().remainingMs / (60 * 60000)) * 360;
    drag = { id: e.pointerId, angle: curDeg, prev: pa };
    svg.setPointerCapture(e.pointerId);
  });
  svg.addEventListener('pointermove', (e) => {
    if (!drag || drag.id !== e.pointerId) return;
    const p = toLocal(e);
    if (!p) return;
    const pa = pointerAngle(p.x, p.y, 150);
    drag.angle = advanceAngle(drag.angle, drag.prev, pa);
    drag.prev = pa;
    const min = Math.max(1, Math.round((drag.angle / 360) * 60));
    api.setDurationMs(min * 60000);
  });
  const endDrag = (e) => {
    if (!drag) return;
    try {
      svg.releasePointerCapture(e.pointerId);
    } catch {}
    drag = null;
  };
  svg.addEventListener('pointerup', endDrag);
  svg.addEventListener('pointercancel', endDrag);

  return {
    update(state, { theme, surface }) {
      img.src =
        theme === 'dark'
          ? './assets/01-aperture-bezel-dark.png'
          : './assets/01-aperture-bezel-light.png';
      svg.style.color = theme === 'dark' ? '#F7F8FA' : '#16171A';
      const isSw = state.kind === 'stopwatch';
      textEl.textContent = formatTime(isSw ? state.elapsedMs : state.remainingMs, isSw);
      const frac = isSw
        ? (state.elapsedMs % 60000) / 60000
        : state.remainingMs / (60 * 60000);
      arc.setAttribute('d', arcPath(frac, 150, 109));
      const tip = pointAt(Math.min(0.9999, Math.max(0, frac)) * 360, 109, 150);
      knob.setAttribute('cx', tip.x.toFixed(2));
      knob.setAttribute('cy', tip.y.toFixed(2));
      knob.style.display = frac > 0.002 ? '' : 'none';
      subEl.hidden = surface.snugWidget;
      subEl.textContent =
        state.phase === 'completed'
          ? '시간 완료'
          : isSw
            ? '경과 시간'
            : `${Math.ceil((state.initialMs || 300000) / 60000)}분 타이머 · 베젤 드래그`;
    },
  };
}

/* ============================================================================
   2. 스플릿 플립 (수용 2 — 개편)
   ============================================================================ */
function createFlipFace(stage, api) {
  stage.innerHTML = `
    <div class="flap-stage">
      <img class="flap-chassis-img" src="./assets/02-flap-chassis.png" alt="스플릿 플립 섀시" />
      <div class="flap-bay min" data-role="minBay" title="클릭하여 시간 입력">
        <div class="flap-hinge"></div>
        <div class="numeral-readout flap-val">
          <span class="numeral-readout-glyph" data-role="minVal">05</span>
        </div>
        <span class="flap-unit">MIN</span>
      </div>
      <div class="flap-bay sec" data-role="secBay" title="클릭하여 시간 입력">
        <div class="flap-hinge"></div>
        <div class="numeral-readout flap-val">
          <span class="numeral-readout-glyph" data-role="secVal">00</span>
        </div>
        <span class="flap-unit">SEC</span>
      </div>
      <button type="button" class="flap-knob-hit" data-role="knob" title="오렌지 노브: 좌클릭 +1분 · 우클릭 -1분 · 휠 ±10초" aria-label="노브 시간 조절"></button>
    </div>
  `;

  const minBay = stage.querySelector('[data-role="minBay"]');
  const secBay = stage.querySelector('[data-role="secBay"]');
  const minEl = stage.querySelector('[data-role="minVal"]');
  const secEl = stage.querySelector('[data-role="secVal"]');
  const knob = stage.querySelector('[data-role="knob"]');

  let prevMin = '';
  let prevSec = '';

  const pulse = (el) => {
    el.classList.remove('flip-pulse');
    void el.offsetWidth;
    el.classList.add('flip-pulse');
  };

  minBay.addEventListener('click', () => api.openQuickInput());
  secBay.addEventListener('click', () => api.openQuickInput());
  knob.addEventListener('click', () => api.adjustMs(60000));
  knob.addEventListener('contextmenu', (e) => {
    e.preventDefault();
    api.adjustMs(-60000);
  });
  knob.addEventListener(
    'wheel',
    (e) => {
      e.preventDefault();
      api.adjustMs(e.deltaY < 0 ? 10000 : -10000);
    },
    { passive: false },
  );

  return {
    update(state) {
      const isSw = state.kind === 'stopwatch';
      const totalSec = isSw
        ? Math.floor(state.elapsedMs / 1000)
        : Math.ceil(state.remainingMs / 1000);
      const m = pad2(Math.floor(totalSec / 60));
      const s = pad2(totalSec % 60);
      if (m !== prevMin) {
        if (prevMin) pulse(minBay);
        minEl.textContent = m;
        prevMin = m;
      }
      if (s !== prevSec) {
        if (prevSec) pulse(secBay);
        secEl.textContent = s;
        prevSec = s;
      }
    },
  };
}

/* ============================================================================
   3. 호라이즌 버니어 — 선형 정밀 눈금자 (신규 1)
   ============================================================================ */
function createVernierFace(stage, api) {
  stage.innerHTML = `
    <div class="ver-stage">
      <div class="numeral-readout ver-digits" data-role="verHit" title="클릭하여 빠른 시간 입력">
        <span class="numeral-readout-glyph" data-role="verText">05:00</span>
      </div>
      <div class="ver-rail-wrap">
        <svg class="ver-scale-svg" viewBox="0 0 960 32" data-role="verScaleSvg" preserveAspectRatio="none"></svg>
        <div class="ver-rail-box" data-role="verRailBox" title="좌우로 드래그해 시간 조절">
          <img class="ver-rail-img" data-role="verImg" src="./assets/03-vernier-rail-light.png" alt="정밀 버니어 레일" />
          <div class="ver-track-overlay">
            <div class="ver-progress-fill" data-role="verFill" style="width: 16.6%;"></div>
            <div class="ver-pointer-head" data-role="verHead" style="left: 16.6%;"></div>
          </div>
        </div>
        <div class="ver-meta-row" data-role="verMeta">
          <span>0분</span>
          <span data-role="verSpanMid">15분</span>
          <span data-role="verSpanMax">30분 · 슬라이더 드래그로 시간 조절</span>
        </div>
      </div>
    </div>
  `;

  const hit = stage.querySelector('[data-role="verHit"]');
  const textEl = stage.querySelector('[data-role="verText"]');
  const scaleSvg = stage.querySelector('[data-role="verScaleSvg"]');
  const railBox = stage.querySelector('[data-role="verRailBox"]');
  const railImg = stage.querySelector('[data-role="verImg"]');
  const fillEl = stage.querySelector('[data-role="verFill"]');
  const headEl = stage.querySelector('[data-role="verHead"]');
  const midLabel = stage.querySelector('[data-role="verSpanMid"]');
  const maxLabel = stage.querySelector('[data-role="verSpanMax"]');
  const metaRow = stage.querySelector('[data-role="verMeta"]');

  hit.addEventListener('click', () => api.openQuickInput());

  let renderedMaxMin = 0;
  function buildScale(maxMin, theme) {
    renderedMaxMin = maxMin;
    scaleSvg.innerHTML = '';
    const leftX = 960 * 0.074;
    const rightX = 960 * (1 - 0.092);
    const span = rightX - leftX;
    for (let i = 0; i <= maxMin; i++) {
      const x = leftX + (i / maxMin) * span;
      const major = i % 5 === 0;
      scaleSvg.appendChild(
        svgEl('line', {
          x1: x.toFixed(1),
          y1: major ? 12 : 20,
          x2: x.toFixed(1),
          y2: 30,
          stroke: theme === 'dark' ? '#E2E4E9' : '#1E1F23',
          'stroke-opacity': major ? '0.62' : '0.26',
          'stroke-width': major ? '2' : '1.2',
        }),
      );
      if (major && i > 0 && i < maxMin && i % 10 === 0) {
        const lbl = svgEl('text', {
          x: x.toFixed(1),
          y: 9,
          'text-anchor': 'middle',
          fill: theme === 'dark' ? '#969BA6' : '#5E5E5B',
          'font-size': '10',
          'font-weight': '600',
          'font-family': 'IBM Plex Mono, monospace',
        });
        lbl.textContent = String(i);
        scaleSvg.appendChild(lbl);
      }
    }
  }

  let dragging = false;
  const applyPointerX = (clientX) => {
    const rect = railBox.getBoundingClientRect();
    const minX = rect.left + rect.width * 0.074;
    const maxX = rect.left + rect.width * (1 - 0.092);
    const f = Math.max(0, Math.min(1, (clientX - minX) / Math.max(1, maxX - minX)));
    const scaleMax = renderedMaxMin || 30;
    const targetMin = Math.max(1, Math.round(f * scaleMax));
    api.setDurationMs(targetMin * 60000);
  };

  railBox.addEventListener('pointerdown', (e) => {
    if (!api.canDragDial() || e.button !== 0) return;
    dragging = true;
    railBox.setPointerCapture(e.pointerId);
    applyPointerX(e.clientX);
  });
  railBox.addEventListener('pointermove', (e) => {
    if (dragging) applyPointerX(e.clientX);
  });
  const stopDrag = (e) => {
    if (!dragging) return;
    dragging = false;
    try {
      railBox.releasePointerCapture(e.pointerId);
    } catch {}
  };
  railBox.addEventListener('pointerup', stopDrag);
  railBox.addEventListener('pointercancel', stopDrag);

  let lastTheme = '';
  return {
    update(state, { theme, surface }) {
      const isSw = state.kind === 'stopwatch';
      textEl.textContent = formatTime(isSw ? state.elapsedMs : state.remainingMs, isSw);
      const scaleMaxMin = (state.initialMs || 300000) > 30 * 60000 ? 60 : 30;
      if (renderedMaxMin !== scaleMaxMin || lastTheme !== theme) {
        buildScale(scaleMaxMin, theme);
        lastTheme = theme;
      }
      railImg.src =
        theme === 'dark'
          ? './assets/03-vernier-rail-dark.png'
          : './assets/03-vernier-rail-light.png';
      railBox.style.setProperty('--ver-aspect', theme === 'dark' ? '960 / 117' : '960 / 205');
      const frac = isSw
        ? (state.elapsedMs % 60000) / 60000
        : Math.max(0, Math.min(1, state.remainingMs / (scaleMaxMin * 60000)));
      const pct = `${(frac * 100).toFixed(2)}%`;
      fillEl.style.width = pct;
      headEl.style.left = pct;
      midLabel.textContent = `${scaleMaxMin / 2}분`;
      maxLabel.textContent = surface.snugWidget
        ? `${scaleMaxMin}분`
        : `${scaleMaxMin}분 · 트랙 드래그로 시간 조절`;
      metaRow.hidden = surface.form === 'strip';
    },
  };
}

/* ============================================================================
   4. 스위스 호롤로지 — 티타늄 아날로그 (신규 2)
   ============================================================================ */
function createSwissFace(stage, api) {
  stage.innerHTML = `
    <div class="dial-frame">
      <img class="dial-bezel-img" src="./assets/04-swiss-bezel.png" alt="스위스 티타늄 베젤" />
      <svg class="dial-svg" viewBox="0 0 300 300" data-role="swSvg" aria-label="아날로그 시계"></svg>
      <div class="numeral-readout swiss-sub-digital" data-role="swHit" title="클릭하여 빠른 시간 입력">
        <span class="numeral-readout-glyph" data-role="swSubText">05:00</span>
      </div>
    </div>
  `;

  const svg = stage.querySelector('[data-role="swSvg"]');
  const subText = stage.querySelector('[data-role="swSubText"]');
  stage.querySelector('[data-role="swHit"]').addEventListener('click', (e) => {
    e.stopPropagation();
    api.openQuickInput();
  });

  const sector = svgEl('path', { fill: 'rgba(255, 159, 10, 0.16)' });
  const ticksG = svgEl('g');
  for (let i = 0; i < 60; i++) {
    const major = i % 5 === 0;
    const p1 = pointAt((i / 60) * 360, major ? 101 : 108, 150);
    const p2 = pointAt((i / 60) * 360, 117, 150);
    ticksG.appendChild(
      svgEl('line', {
        x1: p1.x.toFixed(2),
        y1: p1.y.toFixed(2),
        x2: p2.x.toFixed(2),
        y2: p2.y.toFixed(2),
        stroke: '#16171A',
        'stroke-opacity': major ? '0.88' : '0.32',
        'stroke-width': major ? '3.0' : '1.1',
        'stroke-linecap': 'butt',
      }),
    );
  }
  const numsG = svgEl('g');
  for (let i = 0; i < 12; i++) {
    const p = pointAt((i / 12) * 360, 86, 150);
    const t = svgEl('text', {
      x: p.x.toFixed(2),
      y: p.y.toFixed(2),
      dy: '0.35em',
      'text-anchor': 'middle',
      fill: '#2C2E33',
      'font-size': '11',
      'font-weight': '600',
      'font-family': 'Paperlogy, Freesentation, sans-serif',
    });
    t.textContent = String(i === 0 ? 60 : i * 5);
    numsG.appendChild(t);
  }
  const handTail = svgEl('line', {
    x1: 150,
    y1: 150,
    x2: 150,
    y2: 168,
    stroke: '#FF9F0A',
    'stroke-width': '3.4',
    'stroke-linecap': 'round',
  });
  const hand = svgEl('line', {
    x1: 150,
    y1: 150,
    x2: 150,
    y2: 64,
    stroke: '#FF9F0A',
    'stroke-width': '3.4',
    'stroke-linecap': 'round',
  });
  const lolli = svgEl('circle', { cx: 150, cy: 64, r: 6.5, fill: '#FF9F0A' });
  const hub = svgEl('circle', { cx: 150, cy: 150, r: 5.5, fill: '#16171A' });
  const hubDot = svgEl('circle', { cx: 150, cy: 150, r: 2.0, fill: '#FF9F0A' });
  svg.append(sector, ticksG, numsG, handTail, hand, lolli, hub, hubDot);

  let gesture = null;
  const toLocal = (e) => {
    const m = svg.getScreenCTM();
    return m ? new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse()) : null;
  };
  svg.addEventListener('pointerdown', (e) => {
    if (!api.canDragDial() || e.button !== 0) return;
    const p = toLocal(e);
    if (!p || Math.hypot(p.x - 150, p.y - 150) < 20) return;
    e.preventDefault();
    const pa = pointerAngle(p.x, p.y, 150);
    const curAngle = (api.getState().remainingMs / (60 * 60000)) * 360;
    gesture = { id: e.pointerId, angle: curAngle, prev: pa };
    svg.setPointerCapture(e.pointerId);
  });
  svg.addEventListener('pointermove', (e) => {
    if (!gesture || gesture.id !== e.pointerId) return;
    const p = toLocal(e);
    if (!p) return;
    const pa = pointerAngle(p.x, p.y, 150);
    gesture.angle = advanceAngle(gesture.angle, gesture.prev, pa);
    gesture.prev = pa;
    const min = Math.max(1, Math.round((gesture.angle / 360) * 60));
    api.setDurationMs(min * 60000);
  });
  const endGesture = (e) => {
    if (!gesture) return;
    try {
      svg.releasePointerCapture(e.pointerId);
    } catch {}
    gesture = null;
  };
  svg.addEventListener('pointerup', endGesture);
  svg.addEventListener('pointercancel', endGesture);

  return {
    update(state) {
      const isSw = state.kind === 'stopwatch';
      subText.textContent = formatTime(isSw ? state.elapsedMs : state.remainingMs, isSw);
      const frac = isSw
        ? (state.elapsedMs % 60000) / 60000
        : Math.max(0, Math.min(1, state.remainingMs / (60 * 60000)));
      sector.setAttribute('d', isSw ? '' : sectorPath(frac, 150, 114));
      const deg = frac * 360;
      const tip = pointAt(deg, 86, 150);
      const tail = pointAt((deg + 180) % 360, 18, 150);
      hand.setAttribute('x2', tip.x.toFixed(2));
      hand.setAttribute('y2', tip.y.toFixed(2));
      lolli.setAttribute('cx', tip.x.toFixed(2));
      lolli.setAttribute('cy', tip.y.toFixed(2));
      handTail.setAttribute('x2', tail.x.toFixed(2));
      handTail.setAttribute('y2', tail.y.toFixed(2));
    },
  };
}

/* ============================================================================
   5. 스튜디오 쿼츠 모래시계 — 부피 적분(sandHeights) (신규 3)
   ============================================================================ */
function createHourglassFace(stage, api) {
  stage.innerHTML = `
    <div class="hg-stage">
      <div class="hg-vessel">
        <svg class="hg-sand-svg" viewBox="0 0 200 352" data-role="hgSvg" aria-label="모래량">
          <defs>
            <clipPath id="hgUpperClip">
              <path d="M 48 64 C 48 122 86 154 96 172 L 104 172 C 114 154 152 122 152 64 Z"/>
            </clipPath>
            <clipPath id="hgLowerClip">
              <path d="M 96 180 C 86 198 48 230 48 288 L 152 288 C 152 230 114 198 104 180 Z"/>
            </clipPath>
            <linearGradient id="hgSandGrad" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#FFB84D"/>
              <stop offset="100%" stop-color="#E08200"/>
            </linearGradient>
          </defs>
          <rect x="44" y="64" width="112" height="108" fill="url(#hgSandGrad)" clip-path="url(#hgUpperClip)" data-role="hgUpperRect"/>
          <rect x="44" y="180" width="112" height="108" fill="url(#hgSandGrad)" clip-path="url(#hgLowerClip)" data-role="hgLowerRect"/>
          <line x1="100" y1="172" x2="100" y2="288" stroke="#FF9F0A" stroke-width="2.2" stroke-linecap="round" data-role="hgStream"/>
        </svg>
        <img class="hg-img" data-role="hgImg" src="./assets/05-hourglass-light.png" alt="쿼츠 모래시계" />
      </div>
      <div class="hg-readout-col">
        <div class="numeral-readout hg-digits" data-role="hgHit" title="클릭하여 빠른 시간 입력">
          <span class="numeral-readout-glyph" data-role="hgText">05:00</span>
        </div>
        <div class="hg-pct" data-role="hgPct">남은 모래 100%</div>
      </div>
    </div>
  `;

  const img = stage.querySelector('[data-role="hgImg"]');
  const upperRect = stage.querySelector('[data-role="hgUpperRect"]');
  const lowerRect = stage.querySelector('[data-role="hgLowerRect"]');
  const stream = stage.querySelector('[data-role="hgStream"]');
  const textEl = stage.querySelector('[data-role="hgText"]');
  const pctEl = stage.querySelector('[data-role="hgPct"]');
  stage.querySelector('[data-role="hgHit"]').addEventListener('click', () => api.openQuickInput());

  return {
    update(state, { theme }) {
      img.src =
        theme === 'dark' ? './assets/05-hourglass-dark.png' : './assets/05-hourglass-light.png';
      const isSw = state.kind === 'stopwatch';
      textEl.textContent = formatTime(isSw ? state.elapsedMs : state.remainingMs, isSw);
      const frac = isSw ? (state.elapsedMs % 60000) / 60000 : sandFraction(state);
      const { upper, lower } = sandHeights(frac, 108);
      upperRect.setAttribute('y', String(172 - upper));
      upperRect.setAttribute('height', String(upper));
      lowerRect.setAttribute('y', String(288 - lower));
      lowerRect.setAttribute('height', String(lower));
      stream.style.display = state.phase === 'running' && frac > 0.005 ? '' : 'none';
      pctEl.textContent = isSw
        ? '60초 사이클 흐름'
        : `남은 모래 ${Math.round(frac * 100)}%`;
    },
  };
}

/* ============================================================================
   6. 도트 매트릭스 글래스 — TE × Braun 5×7 원형 도트 (신규 4)
   ============================================================================ */
const DOT_FONT = {
  '0': ['01110', '10001', '10011', '10101', '11001', '10001', '01110'],
  '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  '2': ['01110', '10001', '00001', '00110', '01000', '10000', '11111'],
  '3': ['11110', '00001', '00001', '01110', '00001', '00001', '11110'],
  '4': ['00010', '00110', '01010', '10010', '11111', '00010', '00010'],
  '5': ['11111', '10000', '11110', '00001', '00001', '10001', '01110'],
  '6': ['01110', '10000', '10000', '11110', '10001', '10001', '01110'],
  '7': ['11111', '00001', '00010', '00100', '01000', '01000', '01000'],
  '8': ['01110', '10001', '10001', '01110', '10001', '10001', '01110'],
  '9': ['01110', '10001', '10001', '01111', '00001', '00001', '01110'],
  ':': ['000', '010', '010', '000', '010', '010', '000'],
};

function createMatrixFace(stage, api) {
  stage.innerHTML = `
    <div class="mx-stage">
      <img class="mx-slate-img" src="./assets/06-matrix-slate.png" alt="도트 매트릭스 알루미늄 하우징" />
      <div class="mx-screen" data-role="mxScreen" title="클릭하여 빠른 시간 입력">
        <svg class="mx-svg" viewBox="0 0 360 116" data-role="mxSvg" aria-label="도트 매트릭스 시간"></svg>
      </div>
      <button type="button" class="mx-btn-hit" data-role="mxBtn" title="측면 오렌지 버튼: 시작 / 일시정지" aria-label="시작 또는 일시정지"></button>
    </div>
  `;

  const svg = stage.querySelector('[data-role="mxSvg"]');
  stage.querySelector('[data-role="mxScreen"]').addEventListener('click', () => api.openQuickInput());
  stage.querySelector('[data-role="mxBtn"]').addEventListener('click', () => api.toggleRunPause());

  const dotStep = 10;
  const charOffsets = [52, 112, 170, 208, 268]; // 좌우 대칭 정중앙 MM : SS
  const chars = ['0', '5', ':', '0', '0'];
  const charCells = [];

  chars.forEach((ch, idx) => {
    const cols = ch === ':' ? 3 : 5;
    const x0 = charOffsets[idx];
    const cells = [];
    for (let r = 0; r < 7; r++) {
      for (let c = 0; c < cols; c++) {
        const dot = svgEl('circle', {
          cx: x0 + c * dotStep,
          cy: 12 + r * dotStep,
          r: 3.4,
          fill: '#1D1F24',
        });
        svg.appendChild(dot);
        cells.push({ r, c, dot });
      }
    }
    charCells.push({ isColon: ch === ':', cells });
  });

  // 하단 30개 미세 진행 도트 (대칭 중앙 정렬)
  const barDots = [];
  for (let i = 0; i < 30; i++) {
    const dot = svgEl('circle', {
      cx: 34 + i * 10.1,
      cy: 102,
      r: 2.5,
      fill: '#23262C',
    });
    svg.appendChild(dot);
    barDots.push(dot);
  }

  return {
    update(state) {
      const isSw = state.kind === 'stopwatch';
      const totalSec = isSw
        ? Math.floor(state.elapsedMs / 1000)
        : Math.ceil(state.remainingMs / 1000);
      const text = `${pad2(Math.floor(totalSec / 60))}:${pad2(totalSec % 60)}`;
      const isAmber = state.phase === 'warning' || state.phase === 'completed';
      const activeColor = isAmber ? '#FF9F0A' : '#F4F5F7';

      for (let idx = 0; idx < 5; idx++) {
        const bitmap = DOT_FONT[text[idx]] || DOT_FONT['0'];
        const entry = charCells[idx];
        for (const cell of entry.cells) {
          const on = bitmap[cell.r]?.[cell.c] === '1';
          if (entry.isColon) {
            cell.dot.setAttribute('fill', on ? '#FF9F0A' : '#1D1F24');
          } else {
            cell.dot.setAttribute('fill', on ? activeColor : '#1D1F24');
          }
        }
      }

      const frac = isSw
        ? (state.elapsedMs % 60000) / 60000
        : state.initialMs > 0
          ? state.remainingMs / state.initialMs
          : 0;
      const litCount = Math.round(Math.max(0, Math.min(1, frac)) * 30);
      barDots.forEach((d, i) => {
        d.setAttribute('fill', i < litCount ? '#FF9F0A' : '#23262C');
      });
    },
  };
}

/* ============================================================================
   7. 스튜디오 크로노그래프 — 스톱워치 · 랩 겸용 (신규 5)
   ============================================================================ */
function createChronoFace(stage, api) {
  stage.innerHTML = `
    <div class="ch-stage">
      <div class="ch-watch">
        <img class="ch-bezel-img" src="./assets/07-chrono-graphite.png" alt="스튜디오 크로노그래프" />
        <div class="ch-dial-face">
          <svg class="ch-svg" viewBox="0 0 240 240" data-role="chSvg"></svg>
          <div class="ch-readout" data-role="chHit" title="클릭하여 빠른 시간 입력">
            <div class="numeral-readout ch-digits">
              <span class="numeral-readout-glyph" data-role="chMain">00:00</span><small data-role="chFrac">.00</small>
            </div>
            <span class="ch-mode-tag" data-role="chModeTag">STOPWATCH · 크라운 클릭 모드전환</span>
          </div>
        </div>
        <button type="button" class="ch-pusher-left" data-role="chLeft" title="좌 푸셔: 구간 기록(랩) / 초기화" aria-label="구간 기록 또는 초기화"></button>
        <button type="button" class="ch-crown-hit" data-role="chCrown" title="상단 크라운: 스톱워치 ↔ 카운트다운 전환" aria-label="모드 전환"></button>
        <button type="button" class="ch-pusher-right" data-role="chRight" title="우 푸셔: 시작 / 일시정지" aria-label="시작 또는 일시정지"></button>
      </div>
    </div>
  `;

  const svg = stage.querySelector('[data-role="chSvg"]');
  const mainEl = stage.querySelector('[data-role="chMain"]');
  const fracEl = stage.querySelector('[data-role="chFrac"]');
  const tagEl = stage.querySelector('[data-role="chModeTag"]');

  stage.querySelector('[data-role="chHit"]').addEventListener('click', () => {
    if (api.getState().kind !== 'stopwatch') api.openQuickInput();
  });
  stage.querySelector('[data-role="chCrown"]').addEventListener('click', () => api.toggleChronoKind());
  stage.querySelector('[data-role="chRight"]').addEventListener('click', () => api.toggleRunPause());
  stage.querySelector('[data-role="chLeft"]').addEventListener('click', () => api.leftPusher());

  const ticksG = svgEl('g');
  for (let i = 0; i < 60; i++) {
    const major = i % 5 === 0;
    const p1 = pointAt((i / 60) * 360, major ? 96 : 102, 120);
    const p2 = pointAt((i / 60) * 360, 108, 120);
    ticksG.appendChild(
      svgEl('line', {
        x1: p1.x.toFixed(2),
        y1: p1.y.toFixed(2),
        x2: p2.x.toFixed(2),
        y2: p2.y.toFixed(2),
        stroke: '#222428',
        'stroke-opacity': major ? '0.68' : '0.26',
        'stroke-width': major ? '2.0' : '1.1',
      }),
    );
  }
  const sweepArc = svgEl('path', {
    fill: 'none',
    stroke: '#FF9F0A',
    'stroke-width': '4',
    'stroke-linecap': 'round',
  });
  const needleDot = svgEl('circle', { cx: 120, cy: 12, r: 4.2, fill: '#FF9F0A' });
  svg.append(ticksG, sweepArc, needleDot);

  return {
    update(state, { surface }) {
      const isSw = state.kind === 'stopwatch';
      const formatted = formatTime(isSw ? state.elapsedMs : state.remainingMs, isSw);
      if (isSw) {
        const [m, f] = formatted.split('.');
        mainEl.textContent = m;
        fracEl.hidden = false;
        fracEl.textContent = `.${f || '00'}`;
      } else {
        mainEl.textContent = formatted;
        fracEl.hidden = true;
      }
      const frac = isSw
        ? (state.elapsedMs % 60000) / 60000
        : state.initialMs > 0
          ? state.remainingMs / state.initialMs
          : 0;
      sweepArc.setAttribute('d', arcPath(frac, 120, 108));
      const tip = pointAt(Math.min(0.9999, Math.max(0, frac)) * 360, 108, 120);
      needleDot.setAttribute('cx', tip.x.toFixed(2));
      needleDot.setAttribute('cy', tip.y.toFixed(2));
      needleDot.style.display = frac > 0.002 ? '' : 'none';
      tagEl.hidden = surface.snugWidget;
      tagEl.textContent = isSw ? 'STOPWATCH · 크라운 클릭 카운트다운' : 'COUNTDOWN · 크라운 클릭 스톱워치';
    },
  };
}

const FACE_FACTORIES = {
  aperture: createApertureFace,
  flip: createFlipFace,
  vernier: createVernierFace,
  swiss: createSwissFace,
  hourglass: createHourglassFace,
  matrix: createMatrixFace,
  chrono: createChronoFace,
};

Object.assign(T, { FACE_FACTORIES });
})();
