/* 슉쇽(Shookshok) 랜딩 — 바깥 라이브러리 없이 스크롤 장면·체험판을 그린다.
 * 바깥 요청은 GitHub 릴리스 조회 한 번뿐(release-links.js — 쿠키 없음, 30분 저장, 실패하면 릴리스 페이지 링크 그대로). */
(() => {
  'use strict';

  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const range = (p, a, b) => clamp((p - a) / (b - a));
  const easeOut = (t) => 1 - Math.pow(1 - t, 3);
  const easeIn = (t) => t * t * t;
  const easeIO = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
  const root = document.documentElement;
  const LANG = (root.lang || 'ko').toLowerCase().startsWith('en') ? 'en' : 'ko';
  const COPY = {
    ko: {
      shareTitle: '슉쇽(Shookshok)',
      shareText: '수업·발표 화면 도구 슉쇽 — PC에서 열어 설치하세요.',
      linkCopied: '링크를 복사했어요',
      dlLabel: { exe: 'Windows 설치 파일', zip: 'Windows 휴대용', mac: 'macOS(Apple Silicon)' },
      intelMac: ' · 인텔 Mac 미지원',
      latestVersion: (v, d) => {
        const when = d && !isNaN(d) ? ` · ${d.getFullYear()}. ${d.getMonth() + 1}. ${d.getDate()}.` : '';
        return `최신 v${v}${when}`;
      },
      heroFull: '화면 전체',
      heroMain: '창 › 발표',
      nodes: {
        screen: '화면 전체', main: '창', slide: '슬라이드', title: '제목', earth: '그림',
        jupiter: '그림', saturn: '그림', info: '카드', orbit: '그림', viewer: '창',
        photo: '그림', thumbs: '목록', notes: '창', text: '글', dock: '독', play: '아이콘',
      },
      swapPairs: ['복사했어요', 'Copied', '화면 확대', 'Zoom', '칠판', 'Board', '단축키', 'Shortcuts'],
      copyIdle: '복사',
      copyDone: '복사됨 ✓',
    },
    en: {
      shareTitle: 'Shookshok (슉쇽)',
      shareText: 'Shookshok — Free draw, zoom & capture tool for PC and Mac.',
      linkCopied: 'Link copied',
      dlLabel: { exe: 'Windows installer', zip: 'Windows portable', mac: 'macOS (Apple Silicon)' },
      intelMac: ' · Intel Mac unsupported',
      latestVersion: (v, d) => {
        const months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
        const when = d && !isNaN(d) ? ` · ${months[d.getMonth()]} ${d.getDate()}, ${d.getFullYear()}` : '';
        return `Latest v${v}${when}`;
      },
      heroFull: 'Full screen',
      heroMain: 'Window › Slide',
      nodes: {
        screen: 'Full screen', main: 'Window', slide: 'Slide', title: 'Title', earth: 'Image',
        jupiter: 'Image', saturn: 'Image', info: 'Card', orbit: 'Image', viewer: 'Window',
        photo: 'Image', thumbs: 'List', notes: 'Window', text: 'Notes', dock: 'Dock', play: 'Icon',
      },
      swapPairs: ['Copied', '복사했어요', 'Zoom', '화면 확대', 'Board', '칠판', 'Shortcuts', '단축키'],
      copyIdle: 'Copy',
      copyDone: 'Copied ✓',
    },
  };
  const C = COPY[LANG];
  // 운영체제의 '움직임 줄이기' 설정과 관계없이 모든 모션을 켠다(사용자 요청)
  const reduce = false;
  const IMG_W = 1672;
  const IMG_H = 941;
  const SCREEN_K = 1920 / IMG_W; // 그림 픽셀 → 1920 화면 기준 캡처 크기

  /* 화면에 들어온 동안만 움직이는 체험판 */
  function whenVisible(el, onChange, margin = '0px') {
    const io = new IntersectionObserver((entries) => entries.forEach((e) => onChange(e.isIntersecting)), { rootMargin: margin });
    io.observe(el);
  }

  /* ── 운영체제: 키 이름과 주 버튼 ───────────────── */
  const KEYS = {
    win: { alt: 'Alt', shift: 'Shift', ctrl: 'Ctrl' },
    mac: { alt: '⌥', shift: '⇧', ctrl: '⌘' },
  };
  const KB_MODS = { win: ['Ctrl', 'Win', 'Alt'], mac: ['control', 'option', 'command'] };
  const detectedMac = /mac|iphone|ipad/i.test((navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || navigator.userAgent);
  function setOS(os) {
    root.dataset.os = os;
    $$('[data-k]').forEach((el) => { el.textContent = KEYS[os][el.dataset.k] || el.textContent; });
    $$('[data-kb-mod]').forEach((el, i) => { el.textContent = KB_MODS[os][i]; });
    $$('[data-os-btn]').forEach((el) => el.classList.toggle('is-primary', el.dataset.osBtn === os));
    $$('[data-os-set]').forEach((el) => el.setAttribute('aria-checked', String(el.dataset.osSet === os)));
  }
  setOS(detectedMac ? 'mac' : 'win');
  $$('[data-os-set]').forEach((el) => el.addEventListener('click', () => setOS(el.dataset.osSet)));

  /* ── 휴대폰·태블릿: 이 링크를 PC로 보내기(공유 시트, 없으면 복사) ── */
  const SHARE_URL = ($('link[rel="canonical"]') || {}).href || `${location.origin}/`;
  $$('[data-share-link]').forEach((btn) => btn.addEventListener('click', async () => {
    const label = $('[data-share-label]', btn);
    const say = (text) => { if (label) label.textContent = text; };
    if (navigator.share) {
      try {
        await navigator.share({ title: C.shareTitle, text: C.shareText, url: SHARE_URL });
        return;
      } catch (e) {
        if (e && e.name === 'AbortError') return; // 사용자가 닫음
      }
    }
    try {
      await navigator.clipboard.writeText(SHARE_URL);
      say(C.linkCopied);
    } catch (e) {
      say(SHARE_URL.replace(/^https?:\/\//, '').replace(/\/$/, ''));
    }
  }));

  /* ── 문의 이메일 원클릭 복사 ───────────────────── */
  $$('[data-copy-email]').forEach((btn) => {
    let resetTimer = 0;
    btn.addEventListener('click', async () => {
      const email = btn.dataset.copyEmail || 'sccoding12@gmail.com';
      let ok = false;
      try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
          await navigator.clipboard.writeText(email);
          ok = true;
        }
      } catch (e) { ok = false; }
      if (!ok) {
        try {
          const ta = document.createElement('textarea');
          ta.value = email;
          ta.setAttribute('readonly', '');
          ta.style.position = 'fixed';
          ta.style.opacity = '0';
          document.body.appendChild(ta);
          ta.select();
          ok = document.execCommand('copy');
          document.body.removeChild(ta);
        } catch (e) { ok = false; }
      }
      if (!ok) return;
      clearTimeout(resetTimer);
      btn.textContent = C.copyDone;
      btn.classList.add('is-copied');
      resetTimer = setTimeout(() => {
        btn.textContent = C.copyIdle;
        btn.classList.remove('is-copied');
      }, 1800);
    });
  });

  /* ── 최신 릴리스: 채널별 직접 받기 링크·판·크기(release-links.js) ─────────── */
  (async () => {
    const RL = window.ShookshokReleaseLinks;
    if (!RL) return;
    let storage = null;
    try { storage = window.localStorage; } catch (e) { storage = null; }
    // 인텔 Mac은 DMG(Apple Silicon 전용)를 쓸 수 없다 — 알 수 있는 브라우저(Chromium 계열)에서만 안내한다.
    const uaData = navigator.userAgentData;
    const intelMac = detectedMac && uaData && uaData.getHighEntropyValues
      ? uaData.getHighEntropyValues(['architecture']).then((v) => v.architecture === 'x86').catch(() => false)
      : Promise.resolve(false);
    const [{ picks }, intel] = await Promise.all([RL.load({ fetch: window.fetch.bind(window), storage }), intelMac]);
    const detail = (ch) => {
      const p = picks[ch];
      if (!p) return '';
      const size = RL.formatSize(p.size);
      return `v${p.version}${size ? ` · ${size}` : ''}${ch === 'mac' && intel ? C.intelMac : ''}`;
    };
    $$('[data-dl]').forEach((a) => {
      const ch = a.dataset.dl;
      if (!picks[ch]) return;
      a.href = picks[ch].url;
      a.title = `${C.dlLabel[ch] || ''} ${detail(ch)}`.trim();
    });
    $$('[data-dl-note]').forEach((el) => {
      const text = detail(el.dataset.dlNote);
      if (!text) return;
      if (el.dataset.base == null) el.dataset.base = el.textContent.trim();
      el.textContent = el.dataset.base ? `${el.dataset.base} · ${text}` : text;
    });
    const top = RL.newest(picks);
    if (top) {
      $$('[data-version]').forEach((el) => { el.textContent = `v${top.version}`; });
      const d = top.date ? new Date(top.date) : null;
      $$('[data-version-long]').forEach((el) => { el.textContent = C.latestVersion(top.version, d); });
    }
  })();

  /* ── 등장 모션 ───────────────────────────── */
  const revealIO = new IntersectionObserver((entries) => {
    entries.forEach((e) => {
      if (!e.isIntersecting) return;
      e.target.classList.add('is-in');
      revealIO.unobserve(e.target);
    });
  }, { rootMargin: '0px 0px -8% 0px', threshold: 0.12 });
  $$('[data-reveal]').forEach((el) => revealIO.observe(el));

  /* ── 숫자 올라가기 ──────────────────────────── */
  const countIO = new IntersectionObserver((entries) => {
    entries.forEach((e) => {
      if (!e.isIntersecting) return;
      countIO.unobserve(e.target);
      const el = e.target;
      const to = Number(el.dataset.count);
      if (reduce) return;
      const t0 = performance.now();
      const step = (t) => {
        const k = easeOut(clamp((t - t0) / 1400));
        el.textContent = String(Math.round(to * k));
        if (k < 1) requestAnimationFrame(step);
      };
      el.textContent = '0';
      requestAnimationFrame(step);
    });
  }, { threshold: 0.6 });
  $$('[data-count]').forEach((el) => countIO.observe(el));

  /* ── 조리개(앱 아이콘: 곡선 6날 + 흰 펜촉 + 주황 점) ── */
  function buildIris(svg, uid) {
    const OUT = 118;
    const P = (r, deg) => {
      const a = (deg * Math.PI) / 180;
      return `${(r * Math.cos(a)).toFixed(2)} ${(r * Math.sin(a)).toFixed(2)}`;
    };
    const seam = (a) => [P(0.6, a), P(34, a + 22), P(72, a + 54), P(OUT, a + 92)];
    let defs = '';
    let blades = '';
    for (let i = 0; i < 6; i++) {
      const a = i * 60 - 90;
      const s0 = seam(a);
      const s1 = seam(a + 60);
      const d = `M${s0[0]} C${s0[1]} ${s0[2]} ${s0[3]} A${OUT} ${OUT} 0 0 1 ${s1[3]} C${s1[2]} ${s1[1]} ${s1[0]} Z`;
      const g = `M${s0[0]} C${s0[1]} ${s0[2]} ${s0[3]}`;
      const [x1, y1] = P(56, a + 30).split(' ');
      const [x2, y2] = P(56, a + 108).split(' ');
      defs += `<linearGradient id="${uid}b${i}" gradientUnits="userSpaceOnUse" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"><stop offset="0" stop-color="#6b6d74"/><stop offset=".38" stop-color="#3b3c42"/><stop offset="1" stop-color="#18191c"/></linearGradient>`;
      blades += `<g class="blade" style="--i:${i}"><path d="${d}" fill="url(#${uid}b${i})"/><path d="${g}" fill="none" stroke="#050506" stroke-width="3"/><path d="${g}" fill="none" stroke="rgba(255,255,255,.2)" stroke-width=".8" transform="rotate(1.6)"/></g>`;
    }
    svg.innerHTML = `
<defs>${defs}
  <linearGradient id="${uid}light" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".16"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".38"/></linearGradient>
  <linearGradient id="${uid}rim" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#9a9ca3"/><stop offset=".5" stop-color="#3a3b40"/><stop offset="1" stop-color="#0c0c0e"/></linearGradient>
  <radialGradient id="${uid}core" cx=".42" cy=".36" r=".8"><stop offset="0" stop-color="#2b2c31"/><stop offset="1" stop-color="#121215"/></radialGradient>
  <radialGradient id="${uid}shadow"><stop offset=".78" stop-color="#000" stop-opacity=".75"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>
  <clipPath id="${uid}clip"><circle r="96"/></clipPath>
  <mask id="${uid}hole" maskUnits="userSpaceOnUse" x="-120" y="-120" width="240" height="240"><rect x="-120" y="-120" width="240" height="240" fill="#fff"/><circle class="hole" r="46" fill="#000"/></mask>
</defs>
<circle class="shadow" r="116" cy="8" fill="url(#${uid}shadow)"/>
<g class="rimset">
  <g clip-path="url(#${uid}clip)">
    <g mask="url(#${uid}hole)">
      <g class="blades">${blades}</g>
      <circle r="96" fill="url(#${uid}light)"/>
    </g>
    <circle class="hole-edge" r="46" fill="none" stroke="#050506" stroke-width="4"/>
    <circle class="hole-hl" r="48.2" fill="none" stroke="rgba(255,255,255,.16)" stroke-width="1"/>
  </g>
  <circle r="96" fill="none" stroke="url(#${uid}rim)" stroke-width="2.6"/>
  <circle r="98.6" fill="none" stroke="rgba(0,0,0,.85)" stroke-width="2"/>
</g>
<g class="core"><circle r="46" fill="url(#${uid}core)"/></g>
<g class="nib">
  <path d="M0 -42 L-26.5 4 C-23.5 15 -15 25 -14.5 39 L14.5 39 C15 25 23.5 15 26.5 4 Z" fill="#f4f4f1"/>
  <path d="M0 -40 V1" stroke="#0b0b0c" stroke-width="2.4" stroke-linecap="round"/>
  <circle cx="0" cy="4" r="5.2" fill="#ff6a1a"/>
</g>
<circle class="pulse-ring" cx="0" cy="4" r="6" fill="none" stroke="#ff6a1a" stroke-width="1.2"/>`;
    return {
      blades: $('.blades', svg),
      holes: $$('.hole, .hole-edge, .core circle', svg),
      holeHl: $('.hole-hl', svg),
      rimset: $('.rimset', svg),
    };
  }

  const miniSvg = $('[data-iris-mini]');
  if (miniSvg) buildIris(miniSvg, 'm');

  /* ── 히어로: 모였다가 열리는 조리개 → 수업 화면 → 스마트 캡처 ── */
  const hero = $('[data-hero]');
  const heroSticky = $('.hero__sticky', hero);
  const irisWrap = $('[data-hero-iris]');
  const iris = buildIris($('[data-iris]'), 'h');
  const heroCopy = $('[data-hero-copy]');
  const heroShot = $('[data-hero-shot]');
  const heroFrame = $('[data-hero-frame]');
  const heroSize = $('[data-hero-size]');
  const heroIsland = $('[data-hero-island]');
  const heroFlash = $('[data-hero-flash]');
  const hudF = $('[data-hud-f]');
  const hudZ = $('[data-hud-z]');
  const nav = $('[data-nav]');
  const H = { vw: 0, vh: 0, size: 0, ix: 0, iy: 0, scaleEnd: 4, shotW: 0, fit: 0.86, state: '', done: false, flashT: 0 };
  const MAIN = [13, 50, 1233, 803];
  const pct = (r) => ({ x: (r[0] / IMG_W) * 100, y: (r[1] / IMG_H) * 100, w: ((r[2] - r[0]) / IMG_W) * 100, h: ((r[3] - r[1]) / IMG_H) * 100 });
  const sizeText = (r) => `${Math.round((r[2] - r[0]) * SCREEN_K)} × ${Math.round((r[3] - r[1]) * SCREEN_K)}`;
  function setFrame(el, r) {
    const b = pct(r);
    el.style.setProperty('--x', `${b.x}%`);
    el.style.setProperty('--y', `${b.y}%`);
    el.style.setProperty('--w', `${b.w}%`);
    el.style.setProperty('--h', `${b.h}%`);
  }
  heroFrame.classList.add('cap-frame--live');
  heroIsland.dataset.mode = 'select';

  function layoutHero() {
    H.vw = heroSticky.clientWidth;
    H.vh = heroSticky.clientHeight;
    const wide = H.vw >= 900;
    if (wide) {
      H.size = Math.min(H.vh * 0.6, H.vw * 0.38, 540);
      const cw = Math.min(H.vw - 64, 1200);
      H.ix = (H.vw - cw) / 2 + cw * 0.77 - H.vw / 2;
      H.iy = H.vh * 0.01;
    } else {
      H.size = Math.min(H.vh * 0.34, H.vw * 0.62, 300);
      const navBottom = 14 + nav.offsetHeight;
      const copyTop = heroCopy.offsetTop;
      H.ix = 0;
      H.iy = (navBottom + copyTop) / 2 - H.vh / 2;
    }
    const diag = Math.hypot(H.vw, H.vh) / 2;
    H.scaleEnd = (diag / ((100 * H.size) / 220)) * 1.06;
    H.shotW = Math.max(H.vw, (H.vh * IMG_W) / IMG_H);
    const shotH = (H.shotW * IMG_H) / IMG_W;
    const room = H.vh - (nav.offsetHeight + 14) * 2 - 70;
    H.fit = Math.min((H.vw * 0.9) / H.shotW, room / shotH);
    irisWrap.style.setProperty('--iris-size', `${H.size}px`);
    heroShot.style.setProperty('--shot-w', `${H.shotW}px`);
  }

  function renderHero() {
    const track = hero.offsetHeight - H.vh;
    const p = reduce ? 0 : clamp(-hero.getBoundingClientRect().top / Math.max(1, track));
    const copyOut = range(p, 0.0, 0.08);
    const center = easeIO(range(p, 0.02, 0.17));
    const nibOut = range(p, 0.1, 0.2);
    const open = easeIO(range(p, 0.16, 0.6));
    const grow = easeIn(range(p, 0.2, 0.6));
    const step = easeIO(range(p, 0.62, 0.69));

    hero.style.setProperty('--copy-o', String(1 - copyOut));
    hero.style.setProperty('--copy-y', `${-copyOut * 60}px`);
    hero.style.setProperty('--copy-b', `${copyOut * 10}px`);
    hero.style.setProperty('--glow', String(1 - range(p, 0.1, 0.4)));

    const ix = H.ix * (1 - center);
    const iy = H.iy * (1 - center);
    const scale = lerp(1, 1.12, center) * lerp(1, H.scaleEnd, grow);
    // 구멍은 80까지 빨리 열리고(날개가 고리로 남음), 마지막에 화면 밖으로 밀려난다
    const r = p < 0.44 ? lerp(46, 80, easeOut(range(p, 0.16, 0.44))) : lerp(80, 101, easeIn(range(p, 0.44, 0.6)));
    irisWrap.style.transform = `translate(-50%, -50%) translate(${ix}px, ${iy}px) scale(${scale})`;
    irisWrap.style.opacity = String(1 - range(p, 0.56, 0.62));
    iris.blades.setAttribute('transform', `rotate(${(-84 * open).toFixed(2)})`);
    iris.holes.forEach((c) => c.setAttribute('r', r.toFixed(2)));
    iris.holeHl.setAttribute('r', (r + 2.2).toFixed(2));
    iris.rimset.style.opacity = String(1 - range(p, 0.54, 0.6));
    irisWrap.style.setProperty('--nib-s', String(1 - nibOut * 0.85));
    irisWrap.style.setProperty('--nib-o', String(1 - nibOut));
    irisWrap.style.setProperty('--core-o', String(1 - range(p, 0.16, 0.3)));

    hero.style.setProperty('--hud', String(range(p, 0.05, 0.12) * (1 - range(p, 0.54, 0.6))));
    hudF.textContent = `f/${lerp(16, 1.4, clamp((r - 46) / 55)).toFixed(1)}`;
    hudZ.textContent = `×${scale.toFixed(2)}`;
    const holePx = (r * H.size * scale) / 220;
    hero.style.setProperty('--hole', `${p >= 0.62 ? Math.max(holePx, H.vw + H.vh) : holePx}px`);
    hero.style.setProperty('--hole-x', `${ix}px`);
    hero.style.setProperty('--hole-y', `${iy}px`);
    const shotScale = lerp(lerp(1.32, 1, easeOut(range(p, 0.16, 0.62))), H.fit, step);
    heroShot.style.setProperty('--shot-s', shotScale.toFixed(4));
    heroShot.style.setProperty('--shot-dim', String(lerp(0.42, 0, range(p, 0.16, 0.4))));
    heroShot.style.setProperty('--shot-r', `${step * 14 / H.fit}px`);
    heroShot.style.setProperty('--shot-line', String(step));
    heroShot.style.setProperty('--shot-y', `${step * 18}px`);

    const capIn = range(p, 0.66, 0.7);
    heroFrame.style.setProperty('--frame', String(capIn));
    heroFrame.style.setProperty('--scrim', String(capIn));
    hero.style.setProperty('--isl', String(capIn));
    const state = p < 0.74 ? 'full' : 'main';
    if (state !== H.state) {
      H.state = state;
      setFrame(heroFrame, state === 'full' ? [0, 0, IMG_W, IMG_H] : MAIN);
      heroSize.textContent = state === 'full' ? '1920 × 1080' : sizeText(MAIN);
      $('.crumb', heroIsland).textContent = state === 'full' ? C.heroFull : C.heroMain;
      $('.num', heroIsland).textContent = state === 'full' ? '1920×1080' : sizeText(MAIN).replace(/ /g, '');
    }
    const done = p >= 0.8;
    if (done !== H.done) {
      H.done = done;
      heroIsland.dataset.mode = done ? 'done' : 'select';
      if (done) {
        $('[data-hero-done-size]', heroIsland).textContent = sizeText(MAIN).replace(/ /g, '');
        H.flashT = performance.now();
        flashLoop();
      }
    }
    hero.style.setProperty('--cap', String(range(p, 0.83, 0.89)));
  }
  function flashLoop() {
    const k = clamp((performance.now() - H.flashT) / 520);
    heroFlash.style.opacity = String((1 - k) * 0.85);
    if (k < 1) requestAnimationFrame(flashLoop);
  }

  /* ── 스크롤 한 번에 한 번만 그리기 ─────────────── */
  const progressBar = $('.progress');
  const manifesto = $('[data-words]');
  const classroom = $('[data-parallax]');
  const classroomImg = $('[data-parallax-img]');
  let words = [];
  if (manifesto) {
    words = $$('.w', manifesto);
  }
  let litCount = -1;

  /* 찾지 말고, 누르세요 — 스크롤에 맞춰 F1 잡고 → Alt 2 키우고 → Alt 1 그린다 */
  const trio = $('[data-trio]');
  const trioLayer = $('[data-trio-layer]');
  const trioFrame = $('[data-trio-frame]');
  const trioCursor = $('[data-trio-cursor]');
  const trioIsland = $('[data-trio-island]');
  const trioZ = $('[data-trio-z]');
  const trioFlash = $('[data-trio-flash]');
  const trioSteps = $$('[data-trio-step]');
  const trioInk = $$('[data-ink]');
  const T = { step: -2, snapped: null, shot: false, z: '' };
  const JUP = [629, 392, 794, 557];
  const SLIDE = [14, 97, 1232, 802];
  const JC = [711 / IMG_W, 474 / IMG_H];
  const Z_END = 3.2;
  function sizeTrioInk() {
    const w = trioLayer.clientWidth || 1;
    trioLayer.style.setProperty('--sw', String(4 / ((w / IMG_W) * Z_END)));
  }
  function renderTrio() {
    const r = trio.getBoundingClientRect();
    if (r.bottom < -50 || r.top > innerHeight + 50) return;
    const p = clamp(-r.top / Math.max(1, trio.offsetHeight - innerHeight));
    const lit = Math.round(range(innerHeight - r.top, innerHeight * 0.25, innerHeight * 0.95) * words.length);
    if (lit !== litCount) { litCount = lit; words.forEach((w, i) => w.classList.toggle('on', i < lit)); }

    const step = p < 0.1 ? -1 : p < 0.4 ? 0 : p < 0.66 ? 1 : 2;
    if (step !== T.step) {
      T.step = step;
      trioSteps.forEach((li, i) => li.classList.toggle('is-on', i === step));
      trioIsland.dataset.mode = String(step);
    }
    // 1. 커서가 목성으로 가고, 틀이 슬라이드 → 그림으로 달라붙는다
    const c = easeIO(range(p, 0.1, 0.24));
    trioCursor.style.setProperty('--cx', `${lerp(25, JC[0] * 100, c)}%`);
    trioCursor.style.setProperty('--cy', `${lerp(78, JC[1] * 100, c)}%`);
    trioCursor.style.opacity = String(1 - range(p, 0.4, 0.44));
    const snap = p < 0.27 ? 'slide' : 'jup';
    if (snap !== T.snapped) { T.snapped = snap; setFrame(trioFrame, snap === 'slide' ? SLIDE : JUP); }
    const fo = range(p, 0.17, 0.2) * (1 - range(p, 0.42, 0.47));
    trioFrame.style.setProperty('--frame', String(fo));
    trioFrame.style.setProperty('--scrim', String(fo));
    const shot = p >= 0.34;
    if (shot !== T.shot) {
      T.shot = shot;
      if (shot) { trioFlash.classList.remove('go'); void trioFlash.offsetWidth; trioFlash.classList.add('go'); }
    }
    // 2. 목성을 향해 키운다
    const t = easeIO(range(p, 0.42, 0.6));
    const z = lerp(1, Z_END, t);
    const tx = (lerp(JC[0], 0.5, t) - JC[0] * z) * 100;
    const ty = (lerp(JC[1], 0.5, t) - JC[1] * z) * 100;
    trioLayer.style.transform = `translate(${tx.toFixed(3)}%, ${ty.toFixed(3)}%) scale(${z.toFixed(4)})`;
    const zt = `×${z.toFixed(1)}`;
    if (zt !== T.z) { T.z = zt; trioZ.textContent = zt; }
    // 3. 멈춘 화면 위에 펜으로 표시한다
    trioInk.forEach((path, i) => {
      const a = 0.68 + i * 0.065;
      path.style.strokeDashoffset = String(1 - range(p, a, a + (i === 2 ? 0.03 : 0.08)));
    });
  }
  trioInk.forEach((path) => path.setAttribute('pathLength', '1'));
  sizeTrioInk();
  addEventListener('resize', sizeTrioInk);
  let ticking = false;
  function frame() {
    ticking = false;
    const y = scrollY;
    const max = root.scrollHeight - innerHeight;
    progressBar.style.setProperty('--p', String(clamp(y / Math.max(1, max))));
    nav.classList.toggle('is-scrolled', y > 20);
    renderHero();
    renderTrio();
    if (classroom && !reduce) {
      const r = classroom.getBoundingClientRect();
      if (r.bottom > 0 && r.top < innerHeight) {
        const k = clamp((innerHeight - r.top) / (innerHeight + r.height));
        classroomImg.style.setProperty('--ps', String(lerp(1.2, 1.02, k)));
        classroomImg.style.setProperty('--py', `${lerp(-30, 30, k)}px`);
      }
    }
  }
  const requestFrame = () => { if (!ticking) { ticking = true; requestAnimationFrame(frame); } };
  addEventListener('scroll', requestFrame, { passive: true });
  addEventListener('resize', () => { layoutHero(); requestFrame(); });
  $('.install-help')?.addEventListener('toggle', () => { layoutHero(); requestFrame(); });
  layoutHero();
  frame();

  /* 글꼴이 준비되면 조리개가 모이고 제목이 올라온다 */
  const start = () => {
    if (root.classList.contains('is-loaded')) return;
    layoutHero();
    frame();
    requestAnimationFrame(() => root.classList.add('is-loaded'));
    setTimeout(() => root.classList.add('is-ready'), reduce ? 0 : 2400);
  };
  if (document.fonts && document.fonts.ready) {
    Promise.race([document.fonts.ready, new Promise((r) => setTimeout(r, 900))]).then(start);
  } else start();

  /* ── 메뉴 위치 표시 ─────────────────────────── */
  const spyLinks = $$('[data-spy]');
  const spyIO = new IntersectionObserver((entries) => {
    entries.forEach((e) => {
      if (!e.isIntersecting) return;
      spyLinks.forEach((a) => a.classList.toggle('is-active', a.dataset.spy === e.target.id));
    });
  }, { rootMargin: '-45% 0px -50% 0px' });
  spyLinks.forEach((a) => { const s = document.getElementById(a.dataset.spy); if (s) spyIO.observe(s); });
  ['film', 'faq', 'download', 'community'].forEach((id) => { const s = document.getElementById(id); if (s) spyIO.observe(s); });
  whenVisible(hero, (v) => { if (v) spyLinks.forEach((a) => a.classList.remove('is-active')); }, '-50% 0px -50% 0px');

  /* 휠을 체험판이 먹는 건 잠깐 머문 뒤에만(페이지 스크롤을 빼앗지 않게) */
  function hoverIntent(el) {
    let since = 0;
    el.addEventListener('pointerenter', () => { since = performance.now(); });
    el.addEventListener('pointerleave', () => { since = 0; });
    return () => since > 0 && performance.now() - since > 650;
  }

  /* ── 소개 영상: 누를 때만 받아 소리와 함께 재생하고, 화면에서 벗어나면 멈춘다 ── */
  (() => {
    const wrap = $('[data-film]');
    if (!wrap) return;
    const video = $('[data-film-video]', wrap);
    const play = $('[data-film-play]', wrap);
    let want = false; // 첫 화면 링크를 눌러 내려오는 중: 칸이 충분히 보이면 바로 재생
    video.controls = false; // 스크립트가 없으면 기본 재생 막대가 그대로 남는다
    const start = () => {
      want = false;
      wrap.classList.add('is-playing');
      wrap.classList.remove('is-ended');
      video.controls = true;
      const p = video.play();
      // 브라우저가 소리 있는 재생을 막으면 큰 재생 버튼을 다시 보여 준다
      if (p && p.catch) p.catch(() => { wrap.classList.remove('is-playing'); video.controls = false; });
    };
    play.addEventListener('click', start);
    video.addEventListener('ended', () => {
      wrap.classList.remove('is-playing');
      wrap.classList.add('is-ended');
      video.controls = false;
      const text = $('[data-film-text]', play);
      if (text && play.dataset.again) text.textContent = play.dataset.again;
      if (play.dataset.againLabel) play.setAttribute('aria-label', play.dataset.againLabel);
    });
    new IntersectionObserver(([e]) => {
      if (!e.isIntersecting) { if (!video.paused) video.pause(); return; }
      if (want && e.intersectionRatio >= 0.6) start();
    }, { threshold: [0, 0.6] }).observe(wrap);
    $$('[data-film-link]').forEach((a) => a.addEventListener('click', (ev) => {
      ev.preventDefault();
      want = true;
      setTimeout(() => { want = false; }, 4000); // 내려가다 다른 데로 가면 나중에 저절로 틀지 않는다
      wrap.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }));
  })();

  /* ── 01 스마트 캡처 체험판 ─────────────────── */
  (() => {
    const stage = $('[data-capture]');
    if (!stage) return;
    const screen = $('.stage__screen', stage);
    const frameEl = $('[data-cap-frame]', stage);
    const sizeEl = $('[data-cap-size]', stage);
    const island = $('[data-cap-island]', stage);
    const crumbEl = $('[data-cap-crumb]', stage);
    const numEl = $('[data-cap-num]', stage);
    const doneEl = $('[data-cap-done]', stage);
    const cursor = $('[data-cap-cursor]', stage);
    const flash = $('[data-cap-flash]', stage);
    const card = $('[data-cap-card]', stage);
    const thumb = $('[data-cap-thumb]', stage);
    const cardSize = $('[data-cap-card-size]', stage);
    const N = C.nodes;
    const B = {
      screen: { r: [0, 0, 1672, 941], n: N.screen },
      main: { r: [13, 50, 1233, 803], n: N.main, p: 'screen' },
      slide: { r: [14, 97, 1232, 802], n: N.slide, p: 'main' },
      title: { r: [60, 128, 578, 166], n: N.title, p: 'slide' },
      earth: { r: [425, 433, 512, 519], n: N.earth, p: 'slide' },
      jupiter: { r: [629, 392, 794, 557], n: N.jupiter, p: 'slide' },
      saturn: { r: [798, 416, 996, 528], n: N.saturn, p: 'slide' },
      info: { r: [705, 636, 1202, 771], n: N.info, p: 'slide' },
      orbit: { r: [721, 652, 945, 756], n: N.orbit, p: 'info' },
      viewer: { r: [1260, 52, 1655, 471], n: N.viewer, p: 'screen' },
      photo: { r: [1262, 97, 1654, 381], n: N.photo, p: 'viewer' },
      thumbs: { r: [1326, 392, 1600, 456], n: N.thumbs, p: 'viewer' },
      notes: { r: [1260, 494, 1655, 803], n: N.notes, p: 'screen' },
      text: { r: [1281, 566, 1636, 757], n: N.text, p: 'notes' },
      dock: { r: [579, 843, 1092, 922], n: N.dock, p: 'screen' },
      play: { r: [807, 856, 864, 911], n: N.play, p: 'dock' },
    };
    const ids = Object.keys(B).sort((a, b) => area(B[a].r) - area(B[b].r));
    function area(r) { return (r[2] - r[0]) * (r[3] - r[1]); }
    function hit(x, y) { return ids.find((id) => { const r = B[id].r; return x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]; }) || 'screen'; }
    function up(id, n) { let cur = id; for (let i = 0; i < n && B[cur].p; i++) cur = B[cur].p; return cur; }
    function depth(id) { let d = 0; let cur = id; while (B[cur].p) { cur = B[cur].p; d++; } return d; }
    function crumb(id) {
      if (id === 'screen') return N.screen;
      const chain = [];
      for (let cur = id; cur && cur !== 'screen'; cur = B[cur].p) chain.unshift(B[cur].n);
      return chain.slice(-3).join(' › ');
    }
    const S = { hitId: 'main', level: 0, live: false, shown: '' };
    function show(id) {
      if (id === S.shown) return;
      S.shown = id;
      const r = B[id].r;
      setFrame(frameEl, r);
      const t = sizeText(r);
      sizeEl.textContent = t;
      numEl.textContent = t.replace(/ /g, '');
      crumbEl.textContent = crumb(id);
      island.dataset.mode = 'select';
    }
    let doneTimer = 0;
    let cardTimer = 0;
    function capture() {
      const id = S.shown;
      const r = B[id].r;
      const w = r[2] - r[0];
      const h = r[3] - r[1];
      flash.classList.remove('go');
      void flash.offsetWidth;
      flash.classList.add('go');
      const t = sizeText(r).replace(/ /g, '');
      doneEl.textContent = t;
      island.dataset.mode = 'done';
      thumb.style.aspectRatio = `${w} / ${h}`;
      thumb.style.width = `${Math.min(110, Math.max(46, (54 * w) / h))}px`;
      thumb.style.backgroundSize = `${(IMG_W / w) * 100}% ${(IMG_H / h) * 100}%`;
      thumb.style.backgroundPosition = `${w >= IMG_W ? 0 : (r[0] / (IMG_W - w)) * 100}% ${h >= IMG_H ? 0 : (r[1] / (IMG_H - h)) * 100}%`;
      cardSize.textContent = t;
      card.classList.add('show');
      clearTimeout(doneTimer);
      clearTimeout(cardTimer);
      doneTimer = setTimeout(() => { island.dataset.mode = 'select'; }, 2200);
      cardTimer = setTimeout(() => card.classList.remove('show'), 3000);
    }
    function toImg(e) {
      const rc = screen.getBoundingClientRect();
      return [((e.clientX - rc.left) / rc.width) * IMG_W, ((e.clientY - rc.top) / rc.height) * IMG_H];
    }
    function moveCursor(x, y) {
      cursor.style.setProperty('--cx', `${(x / IMG_W) * 100}%`);
      cursor.style.setProperty('--cy', `${(y / IMG_H) * 100}%`);
    }

    // 자동 시연: 커서가 요소를 옮겨 다니며 틀이 달라붙고, 가끔 휠·찰칵
    const SCRIPT = [
      { at: [711, 470], id: 'jupiter' },
      { at: [900, 708], id: 'info' },
      { at: [900, 708], id: 'slide', wheel: true },
      { at: [1458, 236], id: 'photo' },
      { at: [1466, 424], id: 'thumbs', shot: true },
      { at: [1452, 660], id: 'text' },
      { at: [836, 884], id: 'play' },
      { at: [836, 884], id: 'dock', wheel: true },
      { at: [330, 300], id: 'slide' },
      { at: [330, 300], id: 'main', wheel: true, shot: true },
    ];
    let si = 0;
    let autoTimer = 0;
    let visible = false;
    function autoStep() {
      clearTimeout(autoTimer);
      if (!visible || S.live || reduce) return;
      const s = SCRIPT[si % SCRIPT.length];
      si++;
      moveCursor(s.at[0], s.at[1]);
      setTimeout(() => {
        if (S.live) return;
        show(s.id);
        if (s.shot) setTimeout(() => { if (!S.live) capture(); }, 650);
      }, s.wheel ? 120 : 700);
      autoTimer = setTimeout(autoStep, s.shot ? 2600 : 1500);
    }
    moveCursor(330, 300);
    show('main');
    whenVisible(stage, (v) => { visible = v; if (v) autoStep(); else clearTimeout(autoTimer); });

    let idleTimer = 0;
    function goLive() {
      S.live = true;
      stage.classList.add('is-live');
      clearTimeout(autoTimer);
      clearTimeout(idleTimer);
    }
    function goIdle() {
      clearTimeout(idleTimer);
      idleTimer = setTimeout(() => {
        S.live = false;
        stage.classList.remove('is-live');
        autoStep();
      }, 2400);
    }
    const intent = hoverIntent(screen);
    screen.addEventListener('pointermove', (e) => {
      if (e.pointerType === 'touch') return;
      goLive();
      const [x, y] = toImg(e);
      moveCursor(x, y);
      const h = hit(x, y);
      if (h !== S.hitId) { S.hitId = h; S.level = 0; }
      show(up(S.hitId, S.level));
    });
    screen.addEventListener('pointerleave', goIdle);
    screen.addEventListener('pointerdown', (e) => {
      goLive();
      const [x, y] = toImg(e);
      const h = hit(x, y);
      if (e.pointerType === 'touch') {
        moveCursor(x, y);
        const target = up(h, 0);
        if (target === S.shown) capture(); else { S.hitId = h; S.level = 0; show(target); }
        goIdle();
        return;
      }
      capture();
    });
    screen.addEventListener('wheel', (e) => {
      if (!S.live || !intent()) return;
      const max = depth(S.hitId);
      const next = clamp(S.level + (e.deltaY < 0 ? 1 : -1), 0, max);
      if (next === S.level) return;
      e.preventDefault();
      S.level = next;
      show(up(S.hitId, S.level));
    }, { passive: false });
    stage.addEventListener('keydown', (e) => {
      if (!['ArrowUp', 'ArrowDown', 'Enter', ' '].includes(e.key)) return;
      e.preventDefault();
      goLive();
      if (e.key === 'ArrowUp') S.level = clamp(S.level + 1, 0, depth(S.hitId));
      if (e.key === 'ArrowDown') S.level = clamp(S.level - 1, 0, depth(S.hitId));
      if (e.key === 'Enter' || e.key === ' ') capture();
      else show(up(S.hitId, S.level));
      goIdle();
    });
  })();

  /* ── 02 실시간 확대 체험판 ─────────────────── */
  (() => {
    const stage = $('[data-zoom]');
    if (!stage) return;
    const screen = $('.stage__screen', stage);
    const layer = $('[data-zoom-layer]', stage);
    const valEl = $('[data-zoom-val]', stage);
    const map = $('[data-zoom-map]', stage);
    const view = $('[data-zoom-view]', stage);
    const input = $('[data-zoom-range]');
    const Z = { z: 1, zt: 1, fx: 0.5, fy: 0.5, tx: 0.5, ty: 0.5, live: false, t: 0, last: 0, run: false, manualUntil: 0 };
    let w = 0;
    let h = 0;
    const measure = () => { w = screen.clientWidth; h = screen.clientHeight; };
    measure();
    addEventListener('resize', measure);
    const intent = hoverIntent(screen);
    function tick(now) {
      if (!Z.run) return;
      const dt = Math.min(0.05, (now - (Z.last || now)) / 1000);
      Z.last = now;
      if (!Z.live && now > Z.manualUntil) {
        Z.t += dt;
        Z.zt = 1 + 1.7 * (0.5 - 0.5 * Math.cos(Z.t * 0.55));
        Z.tx = 0.5 + 0.27 * Math.sin(Z.t * 0.33);
        Z.ty = 0.5 + 0.2 * Math.sin(Z.t * 0.47 + 1.2);
      }
      const k = 1 - Math.pow(0.0009, dt);
      Z.z += (Z.zt - Z.z) * k;
      Z.fx += (Z.tx - Z.fx) * k;
      Z.fy += (Z.ty - Z.fy) * k;
      layer.style.transform = `translate3d(${(-Z.fx * w * (Z.z - 1)).toFixed(2)}px, ${(-Z.fy * h * (Z.z - 1)).toFixed(2)}px, 0) scale(${Z.z.toFixed(4)})`;
      valEl.textContent = `×${Z.z.toFixed(1)}`;
      map.style.setProperty('--mm', Z.z > 1.06 ? '1' : '0');
      view.style.left = `${Z.fx * (1 - 1 / Z.z) * 100}%`;
      view.style.top = `${Z.fy * (1 - 1 / Z.z) * 100}%`;
      view.style.width = `${100 / Z.z}%`;
      view.style.height = `${100 / Z.z}%`;
      if (document.activeElement !== input) {
        input.value = Z.z.toFixed(1);
        input.style.setProperty('--fill', `${((Z.z - 1) / 3) * 100}%`);
      }
      requestAnimationFrame(tick);
    }
    whenVisible(stage, (v) => {
      if (reduce) return;
      Z.run = v;
      Z.last = 0;
      if (v) requestAnimationFrame(tick);
    });
    let idle = 0;
    screen.addEventListener('pointermove', (e) => {
      if (e.pointerType === 'touch') return;
      const rc = screen.getBoundingClientRect();
      if (!Z.live) { Z.live = true; Z.zt = Math.max(Z.zt, 2); }
      clearTimeout(idle);
      Z.tx = clamp((e.clientX - rc.left) / rc.width);
      Z.ty = clamp((e.clientY - rc.top) / rc.height);
    });
    screen.addEventListener('pointerleave', () => {
      Z.zt = 1;
      clearTimeout(idle);
      idle = setTimeout(() => { Z.live = false; Z.t = 0; }, 1600);
    });
    screen.addEventListener('wheel', (e) => {
      if (!Z.live || !intent()) return;
      const next = clamp(Z.zt * Math.exp(-e.deltaY * 0.0018), 1, 4);
      if (Math.abs(next - Z.zt) < 0.001) return;
      e.preventDefault();
      Z.zt = next;
    }, { passive: false });
    input.addEventListener('input', () => {
      Z.zt = Number(input.value);
      Z.manualUntil = performance.now() + 5000;
      input.style.setProperty('--fill', `${((Z.zt - 1) / 3) * 100}%`);
      if (reduce) { Z.z = Z.zt; Z.run = true; Z.last = 0; requestAnimationFrame((t) => { tick(t); Z.run = false; }); }
    });
  })();

  /* ── 03 판서 체험판 ─────────────────────────── */
  (() => {
    const stage = $('[data-draw]');
    if (!stage) return;
    const canvas = $('[data-draw-canvas]', stage);
    const ctx = canvas.getContext('2d');
    const strokes = [];
    let color = '#f97316';
    let tool = 'pen';
    let cw = 0;
    let ch = 0;
    function resize() {
      const dpr = Math.min(2, devicePixelRatio || 1);
      cw = canvas.clientWidth;
      ch = canvas.clientHeight;
      canvas.width = Math.round(cw * dpr);
      canvas.height = Math.round(ch * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      render();
    }
    function widthOf(s) {
      const k = cw / 1200;
      return (s.tool === 'marker' ? 20 : s.tool === 'eraser' ? 30 : 4.2) * Math.max(0.6, k);
    }
    function pathOf(s, upto) {
      const pts = s.pts;
      const n = upto == null ? pts.length : Math.min(upto, pts.length);
      ctx.beginPath();
      if (!n) return;
      ctx.moveTo(pts[0][0] * cw, pts[0][1] * ch);
      if (n === 1) { ctx.lineTo(pts[0][0] * cw + 0.1, pts[0][1] * ch); return; }
      for (let i = 1; i < n - 1; i++) {
        const mx = ((pts[i][0] + pts[i + 1][0]) / 2) * cw;
        const my = ((pts[i][1] + pts[i + 1][1]) / 2) * ch;
        ctx.quadraticCurveTo(pts[i][0] * cw, pts[i][1] * ch, mx, my);
      }
      ctx.lineTo(pts[n - 1][0] * cw, pts[n - 1][1] * ch);
    }
    function render() {
      ctx.clearRect(0, 0, cw, ch);
      strokes.forEach((s) => {
        ctx.save();
        ctx.lineCap = s.tool === 'marker' ? 'butt' : 'round';
        ctx.lineJoin = 'round';
        ctx.lineWidth = widthOf(s);
        if (s.tool === 'eraser') {
          ctx.globalCompositeOperation = 'destination-out';
          ctx.strokeStyle = '#000';
        } else if (s.tool === 'marker') {
          ctx.globalCompositeOperation = 'multiply';
          ctx.globalAlpha = 0.42;
          ctx.strokeStyle = s.color;
        } else {
          ctx.strokeStyle = s.color;
          ctx.shadowColor = 'rgba(0,0,0,.18)';
          ctx.shadowBlur = 1.5;
        }
        pathOf(s, s.upto);
        ctx.stroke();
        ctx.restore();
      });
    }
    let raf = 0;
    const schedule = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; render(); }); };
    new ResizeObserver(resize).observe(canvas);

    let cur = null;
    let userDrew = false;
    const pos = (e) => { const rc = canvas.getBoundingClientRect(); return [(e.clientX - rc.left) / rc.width, (e.clientY - rc.top) / rc.height]; };
    canvas.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      userDrew = true;
      canvas.setPointerCapture(e.pointerId);
      cur = { tool, color, pts: [pos(e)] };
      strokes.push(cur);
      schedule();
    });
    canvas.addEventListener('pointermove', (e) => {
      if (!cur) return;
      const evs = e.getCoalescedEvents ? e.getCoalescedEvents() : [e];
      (evs.length ? evs : [e]).forEach((ev) => cur.pts.push(pos(ev)));
      schedule();
    });
    const end = () => { cur = null; };
    canvas.addEventListener('pointerup', end);
    canvas.addEventListener('pointercancel', end);

    $$('.sw', stage).forEach((b) => b.addEventListener('click', () => {
      color = b.dataset.color;
      $$('.sw', stage).forEach((x) => { x.classList.toggle('is-on', x === b); x.setAttribute('aria-pressed', String(x === b)); });
      if (tool === 'eraser') setTool('pen');
    }));
    function setTool(t) {
      tool = t;
      $$('[data-tool]', stage).forEach((x) => { x.classList.toggle('is-on', x.dataset.tool === t); x.setAttribute('aria-pressed', String(x.dataset.tool === t)); });
    }
    $$('[data-tool]', stage).forEach((b) => b.addEventListener('click', () => setTool(b.dataset.tool)));
    $('[data-draw-clear]', stage).addEventListener('click', () => { strokes.length = 0; userDrew = true; render(); });

    // 처음 보일 때 선생님이 쓰듯 세 획을 그린다(사용자가 이미 그렸으면 건너뜀)
    function sunLoop() {
      const pts = [];
      for (let i = 0; i <= 64; i++) {
        const a = (-110 + (i / 64) * 410) * (Math.PI / 180);
        const k = 1 + 0.035 * Math.sin(a * 3) + i * 0.0009;
        pts.push([0.882 + 0.081 * k * Math.cos(a), 0.205 + 0.145 * k * Math.sin(a)]);
      }
      return pts;
    }
    function curve(p0, c, p1, n = 26) {
      const pts = [];
      for (let i = 0; i <= n; i++) {
        const t = i / n;
        pts.push([(1 - t) * (1 - t) * p0[0] + 2 * (1 - t) * t * c[0] + t * t * p1[0], (1 - t) * (1 - t) * p0[1] + 2 * (1 - t) * t * c[1] + t * t * p1[1]]);
      }
      return pts;
    }
    const DEMO = [
      { tool: 'pen', color: '#f97316', pts: sunLoop() },
      { tool: 'pen', color: '#e5484d', pts: curve([0.86, 0.36], [0.95, 0.47], [0.835, 0.545]) },
      { tool: 'pen', color: '#e5484d', pts: [[0.856, 0.524], [0.835, 0.545], [0.866, 0.552]] },
      { tool: 'marker', color: '#f2b705', pts: [[0.228, 0.655], [0.248, 0.715], [0.29, 0.772], [0.36, 0.818], [0.44, 0.852], [0.508, 0.868]] },
    ];
    let played = false;
    whenVisible(stage, (v) => {
      if (!v || played || reduce) return;
      played = true;
      setTimeout(() => {
        if (userDrew) return;
        let di = 0;
        const next = () => {
          if (userDrew || di >= DEMO.length) return;
          const s = { ...DEMO[di++], upto: 0 };
          strokes.push(s);
          const t0 = performance.now();
          const dur = Math.max(320, s.pts.length * 18);
          const run = (t) => {
            if (userDrew && !strokes.includes(s)) return;
            s.upto = Math.ceil(clamp((t - t0) / dur) * s.pts.length);
            render();
            if (s.upto < s.pts.length) requestAnimationFrame(run);
            else { delete s.upto; setTimeout(next, 220); }
          };
          requestAnimationFrame(run);
        };
        next();
      }, 500);
    }, '0px 0px -25% 0px');
  })();

  /* ── 04 벤토: 칠판·타이머·핀·녹화·언어 ─────────── */
  (() => {
    const board = $('[data-board]');
    if (board) {
      const ink = $('[data-board-ink]', board);
      $$('.s', ink).forEach((p, i) => {
        p.style.setProperty('--k', String(i));
        if (p.getTotalLength) p.style.setProperty('--len', String(Math.ceil(p.getTotalLength()) + 2));
      });
      const tabs = $$('[data-tpl-btn]', board);
      const set = (tpl, focus) => {
        board.dataset.tpl = tpl;
        tabs.forEach((b) => { b.setAttribute('aria-selected', String(b.dataset.tplBtn === tpl)); b.tabIndex = b.dataset.tplBtn === tpl ? 0 : -1; });
        if (focus) tabs.find((b) => b.dataset.tplBtn === tpl).focus();
        if (!reduce) { ink.classList.remove('draw'); void ink.getBoundingClientRect(); ink.classList.add('draw'); }
      };
      let touched = false;
      let timer = 0;
      tabs.forEach((b) => b.addEventListener('click', () => { touched = true; set(b.dataset.tplBtn); }));
      board.addEventListener('keydown', (e) => {
        if (!['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
        const i = tabs.findIndex((b) => b.dataset.tplBtn === board.dataset.tpl);
        const n = (i + (e.key === 'ArrowRight' ? 1 : -1) + tabs.length) % tabs.length;
        touched = true;
        set(tabs[n].dataset.tplBtn, true);
      });
      whenVisible(board, (v) => {
        clearInterval(timer);
        if (!v || reduce) return;
        if (!ink.classList.contains('draw')) set(board.dataset.tpl);
        timer = setInterval(() => {
          if (touched) return clearInterval(timer);
          const i = tabs.findIndex((b) => b.dataset.tplBtn === board.dataset.tpl);
          set(tabs[(i + 1) % tabs.length].dataset.tplBtn);
        }, 3400);
      });
    }

    const flip = $('[data-flip]');
    if (flip) {
      const ds = $$('[data-flip-d]', flip);
      let left = 300;
      let timer = 0;
      const paint = () => {
        const s = `${String(Math.floor(left / 60)).padStart(2, '0')}${String(left % 60).padStart(2, '0')}`;
        ds.forEach((d, i) => {
          if (d.textContent !== s[i]) { d.textContent = s[i]; d.classList.remove('tick'); void d.offsetWidth; d.classList.add('tick'); }
        });
      };
      whenVisible(flip, (v) => {
        clearInterval(timer);
        if (!v || reduce) return;
        timer = setInterval(() => { left = left > 0 ? left - 1 : 300; paint(); }, 1000);
      });
    }

    const rec = $('[data-rec-time]');
    if (rec) {
      let sec = 42;
      let timer = 0;
      whenVisible(rec, (v) => {
        clearInterval(timer);
        if (!v || reduce) return;
        timer = setInterval(() => { sec++; rec.textContent = `${String(Math.floor(sec / 60)).padStart(2, '0')}:${String(sec % 60).padStart(2, '0')}`; }, 1000);
      });
    }

    const pin = $('[data-pin]');
    if (pin) {
      let drag = null;
      pin.addEventListener('pointerdown', (e) => {
        const area = pin.parentElement.getBoundingClientRect();
        const rc = pin.getBoundingClientRect();
        drag = { dx: e.clientX - rc.left, dy: e.clientY - rc.top, area };
        pin.setPointerCapture(e.pointerId);
        pin.classList.add('dragging');
      });
      pin.addEventListener('pointermove', (e) => {
        if (!drag) return;
        const x = clamp(e.clientX - drag.area.left - drag.dx, -20, drag.area.width - 60);
        const y = clamp(e.clientY - drag.area.top - drag.dy, -40, drag.area.height - 40);
        pin.style.left = `${x}px`;
        pin.style.top = `${y}px`;
      });
      const stop = () => { drag = null; pin.classList.remove('dragging'); };
      pin.addEventListener('pointerup', stop);
      pin.addEventListener('pointercancel', stop);
    }

    const swap = $('[data-swap]');
    if (swap) {
      const PAIRS = C.swapPairs;
      let i = 0;
      let timer = 0;
      whenVisible(swap, (v) => {
        clearInterval(timer);
        if (!v || reduce) return;
        timer = setInterval(() => {
          swap.classList.add('out');
          setTimeout(() => {
            i = (i + 1) % PAIRS.length;
            swap.textContent = PAIRS[i];
            const isEn = LANG === 'en' ? i % 2 === 0 : i % 2 === 1;
            swap.lang = isEn ? 'en' : 'ko';
            swap.classList.remove('out');
          }, 380);
        }, 2200);
      });
    }

    $$('[data-spot]').forEach((t) => t.addEventListener('pointermove', (e) => {
      const rc = t.getBoundingClientRect();
      t.style.setProperty('--mx', `${e.clientX - rc.left}px`);
      t.style.setProperty('--my', `${e.clientY - rc.top}px`);
    }));
  })();

  /* ── 05 단축키: 목록과 자판이 함께 빛난다 ─────── */
  (() => {
    const wrap = $('[data-keys]');
    if (!wrap) return;
    const kb = $('[data-kb]', wrap);
    const mods = $$('.k--mod', kb);
    mods.forEach((m) => { const s = $('span', m); if (s) { s.removeAttribute('data-k'); s.dataset.kbMod = ''; } });
    setOS(root.dataset.os);
    const btns = $$('[data-combo]', wrap);
    const keyEl = (k) => {
      if (k === 'ctrl') return mods[0];
      if (k === 'alt') return mods[root.dataset.os === 'mac' ? 1 : 2];
      return $(`[data-key="${k}"]`, kb);
    };
    let auto = 0;
    let ai = 0;
    let touched = 0;
    function light(btn) {
      btns.forEach((b) => b.classList.toggle('is-on', b === btn));
      $$('.k.is-on', kb).forEach((k) => k.classList.remove('is-on'));
      if (!btn) return;
      btn.dataset.combo.split(',').forEach((k) => { const el = keyEl(k); if (el) el.classList.add('is-on'); });
    }
    btns.forEach((b) => {
      const on = () => { touched = performance.now(); light(b); };
      b.addEventListener('pointerenter', on);
      b.addEventListener('focus', on);
      b.addEventListener('click', on);
    });
    whenVisible(wrap, (v) => {
      clearInterval(auto);
      if (!v || reduce) return;
      auto = setInterval(() => {
        if (performance.now() - touched < 5000) return;
        const list = btns.filter((b) => b.offsetParent !== null);
        light(list[ai++ % list.length]);
      }, 1700);
    });
  })();
})();
