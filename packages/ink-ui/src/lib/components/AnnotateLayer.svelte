<script>
  import { onMount, untrack } from 'svelte';
  import { t } from '../i18n/index.svelte.js';
  import { normalizeEventTimestamp } from '../ink/coords.js';
  import {
    bakeItem,
    createCanvasTextMeasurer,
    hiddenDiffBBox,
    renderActiveIncremental,
    renderItems,
    renderItemsDirty,
    resolveInkColor,
    sameIdSet,
  } from '../ink/canvasRender.js';
  import { defaultElementAssetCache } from '../ink/elementAssetCache.js';
  import { annotTarget, computeContentBakedRect, computeLiveClipInset, layerView, mosaicItem } from '../models/captureAnnotate.js';
  import { ringCursor } from '../models/drawUi.js';
  import { DEFAULT_FONT_FAMILY, DEFAULT_FONT_WEIGHT, formatCanvasFont, normalizeFontWeight } from '../models/fontPicker.js';
  import TextOverlayControl from './TextOverlayControl.svelte';
  import ElementMiniBar from './ElementMiniBar.svelte';

  /**
   * 캡처 주석 층(4.9, R-CAP-28) — 판서 엔진(InkEngine)·렌더러(canvasRender)를 그대로 쓰는 얇은 부품.
   * DrawCanvas와 달리 바탕이 투명(정지 화면은 네이티브 창·<img>가 이미 그림)하고, 지금 범위(frame)만 덮는다(범위 밖 자동 잘림).
   * - 문서 원점 = 주석을 시작한 범위 왼쪽 위(anchorCss), s = 1. 범위를 옮겨도 주석은 화면 같은 자리
   * - 도형 도구 = 엔진 손그림(pen) + 고정 도형(shapeTool), 모자이크 = 이 층이 끌어서 mosaic 항목을 add 명령으로
   * - 포인터 사건은 오버레이(범위 조정·Rust)로 보내지 않는다. 도구가 없으면 pointer-events: none
   * - 글자: TextOverlayControl이 인라인 편집기(Esc·Ctrl/Cmd+Enter 확정, 한글 조합 보호)와 플로팅 도구를 렌더링한다
   * @type {{
   *   engine: import('../ink/inkEngine.js').InkEngine,
   *   tool?: string | null,
   *   frame: { x: number, y: number, width: number, height: number },
   *   anchorCss: { x: number, y: number },
   *   scale?: number,
   *   platform?: 'windows' | 'macos',
   *   mosaicBlock?: number,
   *   mosaicImage?: CanvasImageSource | null,
   *   mosaicOriginX?: number,
   *   mosaicOriginY?: number,
   *   fontFamily?: string,
   *   fontWeight?: number,
   *   liveClip?: boolean,
   *   onFontFallback?: (family: string) => void,
   *   onRightClick?: () => void,
   *   onElementTextFocusChange?: (focused: boolean) => void,
   *   onCopyAttribution?: (creditText: string) => void,
   *   class?: string,
   * }}
   */
  let {
    engine,
    tool = null,
    frame,
    anchorCss,
    scale = 1,
    platform = 'windows',
    mosaicBlock = 10,
    mosaicImage = null,
    mosaicOriginX = 0,
    mosaicOriginY = 0,
    fontFamily = '',
    fontWeight = DEFAULT_FONT_WEIGHT,
    liveClip = false,
    onFontFallback = undefined,
    onRightClick = () => {},
    onElementTextFocusChange = () => {},
    onCopyAttribution = () => {},
    class: className = '',
  } = $props();

  /** @type {HTMLDivElement | null} */
  let rootEl = $state(null);
  /** @type {HTMLCanvasElement | null} */
  let bakedEl = $state(null);
  /** @type {HTMLCanvasElement | null} */
  let activeEl = $state(null);
  /** @type {HTMLDivElement | null} */
  let ringEl = $state(null);

  /** @type {import('../ink/inkEngine.js').InkEngine['editing']} */
  let editing = $state.raw(null);
  /** @type {import('../ink/inkEngine.js').TextItem | null} */
  let selectedText = $state.raw(null);
  /** @type {any} */
  let selectedElement = $state.raw(null);
  /** @type {import('../ink/inkEngine.js').Rect | null} */
  let selectionBox = $state.raw(null);
  /** @type {'nwse-resize' | 'nesw-resize' | 'ew-resize' | 'ns-resize' | 'move' | 'grabbing' | null} */
  let hoverCursor = $state(null);
  /** @type {string | null} */
  let gestureKind = $state(null);
  /** @type {number | null} */
  let resizingFontPx = $state(null);
  let colorCode = $state('R');
  let widthPx = $state(4);
  let eraserCss = $state(16);
  let ringVisible = $state(false);
  let hasRingPos = $state(false);
  let ringX = 0;
  let ringY = 0;

  // 그리기 상태(반응형 아님 — rAF 안에서만)
  /** @type {CanvasRenderingContext2D | null} */
  let bakedCtx = null;
  /** @type {CanvasRenderingContext2D | null} */
  let activeCtx = null;
  let dpr = 1;
  let canvasW = 0;
  let canvasH = 0;
  /** @type {{ doc: number, hidden: number, active: number, layout: string, image: CanvasImageSource | null | undefined, mosaic: number }} */
  let drawn = { doc: -1, hidden: -1, active: -1, layout: '', image: undefined, mosaic: -1 };
  /** @type {{ x: number, y: number, w: number, h: number } | null} */
  let activeDirty = null;
  /** @type {import('../ink/canvasRender.js').ActiveIncState | null} */
  let incActiveState = null;
  /** @type {HTMLCanvasElement | null} */
  let tailBackupCanvas = null;
  /** @type {Set<string>} */
  let drawnHiddenSet = new Set();
  let raf = 0;
  /** @type {DOMRect | { left: number, top: number }} */
  let rootRect = { left: 0, top: 0 };
  /** @type {{ start: { x: number, y: number }, end: { x: number, y: number } } | null} */
  let mosaicDrag = null;
  let mosaicRev = 0;
  /** @type {number | null} */
  let activePointerId = null;
  let activeButton = -1;

  /** @type {{ x: number, y: number, width: number, height: number }} */
  let bakedRect = $state.raw(untrack(() => ({ x: frame.x, y: frame.y, width: frame.width, height: frame.height })));
  let wasLiveClip = false;

  $effect.pre(() => {
    const f = frame;
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    if (liveClip) {
      if (!wasLiveClip) {
        wasLiveClip = true;
        const target = computeContentBakedRect(engine.items, anchorCss, bakedRect);
        const b = bakedRect;
        if (!b || b.x !== target.x || b.y !== target.y || b.width !== target.width || b.height !== target.height) {
          bakedRect = target;
        }
      }
      return;
    }
    wasLiveClip = false;
    const b = bakedRect;
    if (!b || b.x !== f.x || b.y !== f.y || b.width !== f.width || b.height !== f.height) {
      bakedRect = { x: f.x, y: f.y, width: f.width, height: f.height };
    }
  });

  let view = $derived(layerView(anchorCss, frame));
  let bakeView = $derived(layerView(anchorCss, bakedRect));
  let layoutKey = $derived(`${bakedRect.x}|${bakedRect.y}|${bakedRect.width}|${bakedRect.height}|${anchorCss.x}|${anchorCss.y}|${scale}|${mosaicOriginX}|${mosaicOriginY}`);
  let liveClipInset = $derived(liveClip ? computeLiveClipInset(bakedRect, frame) : undefined);
  let stageTransform = $derived(
    liveClip || (bakedRect.x === frame.x && bakedRect.y === frame.y)
      ? 'translate3d(0, 0, 0)'
      : `translate3d(${bakedRect.x - frame.x}px, ${bakedRect.y - frame.y}px, 0)`,
  );
  let activeFont = $derived(fontFamily || DEFAULT_FONT_FAMILY);
  let activeWeight = $derived(normalizeFontWeight(fontWeight));

  /** @type {HTMLCanvasElement | null} */
  let mosaicScratch = null;

  /** @param {number} w @param {number} h */
  function createCanvas(w, h) {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }

  /** @param {number} w @param {number} h */
  function createMosaicScratch(w, h) {
    if (!mosaicScratch) mosaicScratch = document.createElement('canvas');
    if (mosaicScratch.width !== w) mosaicScratch.width = w;
    if (mosaicScratch.height !== h) mosaicScratch.height = h;
    return mosaicScratch;
  }

  /** @param {number} w @param {number} h */
  function createTailCanvas(w, h) {
    if (typeof document === 'undefined') return null;
    if (!tailBackupCanvas) tailBackupCanvas = document.createElement('canvas');
    if (tailBackupCanvas.width < w) tailBackupCanvas.width = w;
    if (tailBackupCanvas.height < h) tailBackupCanvas.height = h;
    return tailBackupCanvas;
  }

  function schedule() {
    if (!raf && typeof requestAnimationFrame === 'function') raf = requestAnimationFrame(paint);
  }

  /** 백버퍼 = bakedRect CSS × dpr(= 물리 px). 축소 드래그 중에는 캐시를 유지해 재할당 없이 클리핑한다. */
  function ensureSize() {
    if (!bakedEl || !activeEl) return;
    const d = (typeof window !== 'undefined' && window.devicePixelRatio) || scale || 1;
    const w = Math.max(1, Math.round(bakedRect.width * d));
    const h = Math.max(1, Math.round(bakedRect.height * d));
    if (w === canvasW && h === canvasH && d === dpr) return;
    dpr = d;
    canvasW = w;
    canvasH = h;
    for (const c of [bakedEl, activeEl]) {
      c.width = w;
      c.height = h;
    }
    activeDirty = null;
    drawn.layout = '';
  }

  let domDirty = false;

  function paint() {
    raf = 0;
    if (domDirty) {
      domDirty = false;
      syncDom();
    }
    if (!bakedCtx || !activeCtx) return;
    ensureSize();
    const e = engine;
    const v = bakeView;
    const base = {
      view: v,
      dpr,
      canvasW,
      canvasH,
      background: /** @type {'frame'} */ ('frame'),
      image: mosaicImage,
      imageScale: scale,
      imageOriginX: mosaicOriginX,
      imageOriginY: mosaicOriginY,
      interacting: Boolean(e.gesture),
      createCanvas: createMosaicScratch,
    };
    const layoutChanged = drawn.layout !== layoutKey;
    const imageChanged = drawn.image !== mosaicImage;
    const docChanged = e.revs.doc !== drawn.doc;
    const hiddenChanged = e.revs.hidden !== drawn.hidden;
    if (layoutChanged || imageChanged || docChanged || hiddenChanged) {
      const canInc = !layoutChanged && !imageChanged;
      const eraseCommitted = Boolean(
        canInc &&
          docChanged &&
          e.lastErase &&
          e.lastErase.docRev === e.revs.doc &&
          e.revs.doc === drawn.doc + 1 &&
          e.hidden.size === 0 &&
          sameIdSet(drawnHiddenSet, e.lastErase.ids),
      );
      if (eraseCommitted) {
        // 이미 숨겨져 그려진 항목 제거 → 재그리기 0
      } else if (canInc && docChanged && !hiddenChanged) {
        const pending = e.getPendingAppendsSince(drawn.doc);
        if (pending) {
          for (let i = 0; i < pending.length; i++) bakeItem(bakedCtx, pending[i], base);
        } else if (e.lastErase && e.lastErase.docRev === e.revs.doc && e.revs.doc === drawn.doc + 1 && e.lastErase.dirtyRect) {
          renderItemsDirty(bakedCtx, e.items, e.lastErase.dirtyRect, { ...base, hidden: e.hidden });
        } else {
          renderItems(bakedCtx, e.items, { ...base, hidden: e.hidden });
        }
      } else if (canInc && hiddenChanged && !docChanged) {
        const diffRect = hiddenDiffBBox(e.items, drawnHiddenSet, e.hidden);
        if (diffRect) renderItemsDirty(bakedCtx, e.items, diffRect, { ...base, hidden: e.hidden });
      } else {
        renderItems(bakedCtx, e.items, { ...base, hidden: e.hidden });
      }
    }
    if (layoutChanged || imageChanged || docChanged || hiddenChanged || e.revs.active !== drawn.active || mosaicRev !== drawn.mosaic) {
      if (layoutChanged) {
        activeCtx.setTransform(1, 0, 0, 1, 0, 0);
        activeCtx.clearRect(0, 0, canvasW, canvasH);
        activeDirty = null;
        incActiveState = null;
      } else if (imageChanged || docChanged || hiddenChanged) {
        incActiveState = null;
      }
      const pv = e.getPreview({ zeroCopyMove: true });
      const items = pv.items.slice();
      const m = mosaicDrag ? mosaicItem(mosaicDrag.start, mosaicDrag.end, mosaicBlock, 'preview') : null;
      if (m) items.push(m);
      const activeRes = renderActiveIncremental(
        activeCtx,
        {
          items,
          movedItems: pv.movedItems,
          moveOffset: pv.moveOffset,
          marquee: null,
          selectionBox: e.selectionBox(),
          hoverBox: e.hoverBox(),
          handles: e.selection.length === 1,
          eightWay: e.isSingleElementSelected(),
        },
        { ...base, activeCanvas: activeEl, createTailCanvas },
        activeDirty,
        incActiveState,
      );
      activeDirty = activeRes.dirty;
      incActiveState = activeRes.incState;
    }
    if (hiddenChanged) {
      drawnHiddenSet = new Set(e.hidden);
    }
    drawn = { doc: e.revs.doc, hidden: e.revs.hidden, active: e.revs.active, layout: layoutKey, image: mosaicImage, mosaic: mosaicRev };
  }

  function syncDom() {
    const e = engine;
    if (e.editing !== editing) editing = e.editing;
    const nextSelText = e.selectedTextItem();
    const nextSelEl = e.selectedElementItem?.() ?? null;
    const nextSelBox = (nextSelText || nextSelEl) ? e.selectionBox() : null;
    const nextHoverCursor = e.hoverCursor();
    const nextGestureKind = e.gesture?.kind ?? null;
    const nextResizingFontPx =
      e.gesture?.kind === 'resize' && e.gesture.fontAfter != null
        ? Math.max(1, Math.round(e.gesture.fontAfter * e.view.s))
        : null;
    if (nextSelText !== selectedText) selectedText = nextSelText;
    if (nextSelEl !== selectedElement) selectedElement = nextSelEl;
    const selBoxSame =
      nextSelBox === selectionBox ||
      (Boolean(nextSelBox && selectionBox) &&
        nextSelBox.x === selectionBox.x &&
        nextSelBox.y === selectionBox.y &&
        nextSelBox.w === selectionBox.w &&
        nextSelBox.h === selectionBox.h);
    if (!selBoxSame) selectionBox = nextSelBox;
    if (nextHoverCursor !== hoverCursor) hoverCursor = nextHoverCursor;
    if (nextGestureKind !== gestureKind) gestureKind = nextGestureKind;
    if (nextResizingFontPx !== resizingFontPx) resizingFontPx = nextResizingFontPx;
    colorCode = e.color;
    widthPx = e.widthPx;
    eraserCss = e.eraserRadius * 2;
  }

  /** @param {EventTarget | null} target */
  function isTextUiTarget(target) {
    return typeof Element === 'function' && target instanceof Element && Boolean(target.closest('.ink-text-overlay, .ink-el-minibar'));
  }

  /**
   * 사건 → 엔진 표본(문서 좌표 = 층 안 CSS − 보기 원점). 사용자 수정 키(Shift·Ctrl·Tab)를 그대로 넘긴다.
   * @param {PointerEvent} ev
   * @param {PointerEvent} [parent]
   */
  function sampleOf(ev, parent = ev) {
    const v = view;
    return {
      x: ev.clientX - rootRect.left - v.tx,
      y: ev.clientY - rootRect.top - v.ty,
      t: normalizeEventTimestamp(ev.timeStamp),
      button: parent.button,
      buttons: parent.buttons,
      pressure: ev.pressure,
      pointerType: parent.pointerType,
      shiftKey: parent.shiftKey,
      ctrlKey: parent.ctrlKey,
      altKey: parent.altKey,
      metaKey: parent.metaKey,
    };
  }

  /** @param {HTMLElement} node */
  function initRingPos(node) {
    if (hasRingPos) {
      node.style.transform = `translate(${ringX}px, ${ringY}px)`;
    }
  }

  /** @param {PointerEvent | MouseEvent} ev */
  function moveRing(ev) {
    if (rootEl && liveClip) rootRect = rootEl.getBoundingClientRect();
    ringX = ev.clientX - rootRect.left;
    ringY = ev.clientY - rootRect.top;
    hasRingPos = true;
    if (!ringEl) return;
    ringEl.style.transform = `translate(${ringX}px, ${ringY}px)`;
  }

  /** @param {PointerEvent} ev */
  function handlePointerDown(ev) {
    if (!tool || isTextUiTarget(ev.target)) return;
    ev.stopPropagation();
    ev.preventDefault();
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    const isStandaloneRight = ev.button === 2 && (ev.buttons & 1) === 0;
    if (activePointerId !== null && ev.pointerId !== activePointerId) {
      // 단독 우클릭, 또는 새 primary 포인터(펜·터치는 누를 때마다 새 id): 남은 포인터는 pointerup을 놓친 것으로 본다.
      // primary가 아닌 둘째 손가락은 무시.
      if (isStandaloneRight || ev.isPrimary) {
        activePointerId = null;
        activeButton = -1;
        mosaicDrag = null;
      } else {
        return;
      }
    }
    if (ev.button === 2) {
      if (engine.gesture && engine.gesture.kind !== 'swallow') {
        engine.pointerCancel();
      }
      if (engine.editing) {
        engine.commitText();
        engine.notify();
      }
      onRightClick();
      return;
    }
    const isPenEraser = ev.button === 5 || (ev.pointerType === 'pen' && (ev.buttons & 32) !== 0 && (ev.button === 0 || ev.button === 5));
    if (ev.button !== 0 && !isPenEraser) return;
    activePointerId = ev.pointerId;
    activeButton = ev.button;
    try {
      rootEl?.setPointerCapture(ev.pointerId);
    } catch {
      // 포인터가 이미 사라짐
    }
    ringVisible = true;
    moveRing(ev);
    const s = sampleOf(ev);
    if (annotTarget(tool).mosaic && !isPenEraser) {
      if (engine.editing) {
        engine.commitText();
        engine.notify();
      }
      mosaicDrag = { start: { x: s.x, y: s.y }, end: { x: s.x, y: s.y } };
      mosaicRev++;
      schedule();
      return;
    }
    engine.pointerDown(s);
    if (!engine.gesture) {
      activePointerId = null;
      activeButton = -1;
    }
    if (tool === 'text' && engine.editing && !engine.editing.id) {
      engine.editing = /** @type {any} */ ({ ...engine.editing, fontFamily: activeFont, fontWeight: activeWeight });
      engine.notify();
    }
    schedule();
  }

  /** @param {PointerEvent} ev */
  function handlePointerMove(ev) {
    if (!tool) return;
    if (activePointerId !== null && ev.pointerId !== activePointerId) return;
    ev.stopPropagation();
    moveRing(ev);
    if (!isTextUiTarget(ev.target)) ringVisible = true;
    if (ev.pointerType === 'mouse' && ev.buttons === 0 && (mosaicDrag || (engine.gesture && engine.gesture.kind !== 'swallow'))) {
      const recoveredBtn = engine.gesture?.button ?? (activeButton >= 0 ? activeButton : 0);
      activePointerId = null;
      activeButton = -1;
      try {
        if (rootEl?.hasPointerCapture?.(ev.pointerId)) rootEl.releasePointerCapture(ev.pointerId);
      } catch {
        // 캡처가 이미 풀림
      }
      if (mosaicDrag) {
        const s = sampleOf(ev);
        const item = mosaicItem(mosaicDrag.start, { x: s.x, y: s.y }, mosaicBlock, 'mosaic');
        mosaicDrag = null;
        mosaicRev++;
        if (item) {
          engine.push({ type: 'add', page: engine.doc.activePage, item: { ...item, id: engine.nextId() } });
          engine.notify();
        }
      } else {
        // 다시 들어온 지점까지 선을 잇지 않고 마지막으로 그린 점에서 확정
        engine.pointerUp({ ...sampleOf(ev), button: recoveredBtn }, { appendLast: false });
      }
      schedule();
      return;
    }
    if (mosaicDrag) {
      const s = sampleOf(ev);
      mosaicDrag.end = { x: s.x, y: s.y };
      mosaicRev++;
      schedule();
      return;
    }
    if (isTextUiTarget(ev.target) && !engine.gesture) return;
    const list = typeof ev.getCoalescedEvents === 'function' ? ev.getCoalescedEvents() : [];
    const batch = [];
    for (const c of list.length ? list : [ev]) batch.push(sampleOf(c, ev));
    engine.pointerMoveBatch(batch);
  }

  /** @param {PointerEvent} ev */
  function handlePointerUp(ev) {
    if (!tool) return;
    if (activePointerId !== null && ev.pointerId !== activePointerId) return;
    // 버튼이 달라도 모든 버튼이 떼졌으면(buttons===0) 제스처를 마친다 — 왼·오른쪽을 함께 누르고 오른쪽을 나중에 뗀 경우
    const otherButtonUp = activeButton !== -1 && ev.button !== activeButton;
    if (otherButtonUp && ev.buttons !== 0) return;
    const upButton = otherButtonUp ? activeButton : ev.button;
    activePointerId = null;
    activeButton = -1;
    ev.stopPropagation();
    try {
      rootEl?.releasePointerCapture(ev.pointerId);
    } catch {
      // 캡처가 이미 풀림
    }
    if (mosaicDrag) {
      const s = sampleOf(ev);
      const item = mosaicItem(mosaicDrag.start, { x: s.x, y: s.y }, mosaicBlock, 'mosaic');
      mosaicDrag = null;
      mosaicRev++;
      if (item) {
        // 엔진 명령으로 쌓는다 — 실행 취소·다시 실행·지우개가 판서와 똑같이
        engine.push({ type: 'add', page: engine.doc.activePage, item: { ...item, id: engine.nextId() } });
        engine.notify();
      }
      schedule();
      return;
    }
    if (isTextUiTarget(ev.target) && !engine.gesture) return;
    engine.pointerUp({ ...sampleOf(ev), button: upButton });
    moveRing(ev);
    if (!isTextUiTarget(ev.target)) ringVisible = true;
    schedule();
  }

  function handlePointerCancel() {
    activePointerId = null;
    activeButton = -1;
    mosaicDrag = null;
    mosaicRev++;
    engine.pointerCancel();
    schedule();
  }

  /** @param {PointerEvent} ev */
  function handleLostPointerCapture(ev) {
    if (activePointerId !== ev.pointerId) return;
    activePointerId = null;
    activeButton = -1;
    if (mosaicDrag) {
      mosaicDrag = null;
      mosaicRev++;
    }
    if (engine.gesture) {
      engine.pointerCancel();
    }
    schedule();
  }

  function handlePointerLeave() {
    engine.pointerLeave();
    ringVisible = false;
  }

  /** @param {MouseEvent} ev */
  function handleDblClick(ev) {
    // 도구를 고른 동안 더블클릭은 복사가 아니다(범위 안 그리기 · 텍스트 재편집)
    if (!tool) return;
    ev.stopPropagation();
    if (isTextUiTarget(ev.target)) return;
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    const v = view;
    engine.doubleClick({
      x: ev.clientX - rootRect.left - v.tx,
      y: ev.clientY - rootRect.top - v.ty,
      t: normalizeEventTimestamp(ev.timeStamp),
      button: 0,
    });
    schedule();
  }

  /** @param {MouseEvent} ev */
  function handleContextMenu(ev) {
    ev.preventDefault();
    ev.stopPropagation();
  }

  onMount(() => {
    if (!bakedEl || !activeEl) return;
    const updateRootRect = () => {
      if (rootEl) rootRect = rootEl.getBoundingClientRect();
    };
    updateRootRect();
    const ro = typeof ResizeObserver !== 'undefined' && rootEl ? new ResizeObserver(updateRootRect) : null;
    if (ro && rootEl) ro.observe(rootEl);
    bakedCtx = bakedEl.getContext('2d', { alpha: true });
    activeCtx = activeEl.getContext('2d', { alpha: true });
    const measureCtx = createCanvas(1, 1).getContext('2d');
    if (measureCtx) engine.measureText = createCanvasTextMeasurer(measureCtx);
    const unsubscribe = engine.subscribe(() => {
      if (engine.editing !== editing) {
        domDirty = false;
        syncDom();
      } else {
        domDirty = true;
      }
      schedule();
    });
    const unsubAssets = defaultElementAssetCache.subscribe(() => {
      if (engine.items.some((it) => it.kind === 'element' && it.assetKind !== 'parametric')) {
        drawn.doc = -1;
        drawn.active = -1;
        schedule();
      }
    });
    syncDom();
    schedule();
    return () => {
      ro?.disconnect();
      unsubscribe();
      unsubAssets();
      if (raf && typeof cancelAnimationFrame === 'function') cancelAnimationFrame(raf);
      raf = 0;
      for (const c of [bakedEl, activeEl, mosaicScratch, tailBackupCanvas]) {
        if (c) {
          c.width = 0;
          c.height = 0;
        }
      }
      mosaicScratch = null;
      tailBackupCanvas = null;
      incActiveState = null;
    };
  });

  $effect(() => {
    void layoutKey;
    void mosaicImage;
    void tool;
    schedule();
  });

  $effect(() => {
    const fam = activeFont;
    const w = activeWeight;
    let cancelled = false;
    if (engine.editing) {
      const cur = /** @type {any} */ (engine.editing);
      if (cur.fontFamily !== fam || cur.fontWeight !== w) {
        engine.editing = { ...cur, fontFamily: fam, fontWeight: w };
        engine.revs.active++;
        engine.notify();
      }
    }
    if (typeof document !== 'undefined' && document.fonts && typeof document.fonts.load === 'function') {
      Promise.resolve(document.fonts.load(formatCanvasFont(24, fam, w), '가A1'))
        .then(() => {
          if (cancelled) return;
          drawn.doc = -1;
          schedule();
        })
        .catch(() => {
          if (!cancelled) onFontFallback?.(fam);
        });
    }
    return () => {
      cancelled = true;
    };
  });

  let ring = $derived.by(() => {
    if (tool === 'eraser') {
      return {
        kind: 'eraser',
        diameter: Math.max(10, eraserCss),
        dot: 0,
        color: resolveInkColor('W', 'frame'),
        dotOpacity: 0,
      };
    }
    if (tool === 'pen' || tool === 'marker') {
      return {
        kind: tool === 'marker' ? 'marker' : 'pen',
        diameter: Math.max(14, widthPx + 10),
        dot: Math.max(2, widthPx),
        color: resolveInkColor(colorCode, 'frame'),
        dotOpacity: tool === 'marker' ? 0.38 : 1,
      };
    }
    return null;
  });
  let activeRingCursor = $derived(ring && !hoverCursor ? ringCursor(ring) : null);
  let showDomRing = $derived(Boolean(activeRingCursor?.dom && ringVisible && hasRingPos));
</script>

<div
  bind:this={rootEl}
  class="ink-annot {className}"
  data-tool={tool ?? undefined}
  data-hover-cursor={hoverCursor ?? undefined}
  data-live-clip={liveClip ? 'true' : undefined}
  style:cursor={activeRingCursor?.css ?? undefined}
  role="application"
  aria-label={t('capture.layer.label')}
  style:left={liveClip ? '0px' : `${frame.x}px`}
  style:top={liveClip ? '0px' : `${frame.y}px`}
  style:width={liveClip ? `${Math.max(0, bakedRect.width)}px` : `${Math.max(0, frame.width)}px`}
  style:height={liveClip ? `${Math.max(0, bakedRect.height)}px` : `${Math.max(0, frame.height)}px`}
  style:transform={liveClip ? `translate3d(${bakedRect.x}px, ${bakedRect.y}px, 0)` : undefined}
  style:clip-path={liveClipInset}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerCancel}
  onlostpointercapture={handleLostPointerCapture}
  onpointerleave={handlePointerLeave}
  onpointerenter={(ev) => {
    if (rootEl) rootRect = rootEl.getBoundingClientRect();
    ringVisible = true;
    moveRing(ev);
  }}
  ondblclick={handleDblClick}
  oncontextmenu={handleContextMenu}
>
  <div
    class="ink-annot-stage"
    style:width={`${Math.max(0, bakedRect.width)}px`}
    style:height={`${Math.max(0, bakedRect.height)}px`}
    style:transform={stageTransform}
  >
    <canvas bind:this={bakedEl} class="ink-annot-layer"></canvas>
    <canvas bind:this={activeEl} class="ink-annot-layer"></canvas>
  </div>

  <TextOverlayControl
    {engine}
    {editing}
    {selectedText}
    {selectionBox}
    {view}
    viewport={{ w: Math.max(1, frame.width), h: Math.max(1, frame.height) }}
    background="frame"
    autoInkColor={true}
    {activeFont}
    {activeWeight}
    {platform}
    {gestureKind}
    {resizingFontPx}
    hideBar={liveClip || !tool}
    focusDetail="annot-text"
    stopKeyPropagation={true}
    ariaLabel={t('capture.layer.textLabel')}
  />

  {#if selectedElement && !editing && !liveClip && tool}
    <ElementMiniBar
      {engine}
      item={selectedElement}
      {selectionBox}
      {view}
      viewport={{ w: Math.max(1, frame.width), h: Math.max(1, frame.height) }}
      background="frame"
      autoInkColor={true}
      attribution={selectedElement.attribution ?? null}
      onTextFocusChange={onElementTextFocusChange}
      {onCopyAttribution}
    />
  {/if}

  {#if showDomRing && ring}
    <div
      bind:this={ringEl}
      use:initRingPos
      class="ink-annot-ring"
      data-visible={ringVisible ? 'true' : undefined}
      style:width={`${ring.diameter}px`}
      style:height={`${ring.diameter}px`}
      style:margin-left={`${-ring.diameter / 2}px`}
      style:margin-top={`${-ring.diameter / 2}px`}
      style:border-color={ring.color}
    >
      {#if ring.dot > 0}
        <span
          class="ink-annot-ring-dot"
          style:width={`${ring.dot}px`}
          style:height={`${ring.dot}px`}
          style:background={ring.color}
          style:opacity={ring.dotOpacity}
        ></span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .ink-annot {
    position: absolute;
    overflow: hidden;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    pointer-events: none;
    cursor: crosshair;
    cursor: var(--ink-cursor-crosshair, crosshair);
    z-index: 3;
  }

  .ink-annot[data-tool] {
    pointer-events: auto;
  }

  .ink-annot[data-tool='text'] {
    cursor: text;
  }

  .ink-annot[data-hover-cursor='move'] {
    cursor: move;
  }

  .ink-annot[data-hover-cursor='grabbing'] {
    cursor: grabbing;
  }

  .ink-annot[data-hover-cursor='nwse-resize'] {
    cursor: nwse-resize;
  }

  .ink-annot[data-hover-cursor='nesw-resize'] {
    cursor: nesw-resize;
  }

  .ink-annot[data-hover-cursor='ew-resize'] {
    cursor: ew-resize;
  }

  .ink-annot[data-hover-cursor='ns-resize'] {
    cursor: ns-resize;
  }

  .ink-annot-stage {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
  }

  .ink-annot-layer {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .ink-annot-ring {
    position: absolute;
    left: 0;
    top: 0;
    box-sizing: border-box;
    border: 2px solid;
    border-radius: 50%;
    box-shadow: var(--ink-annot-ring-shadow);
    pointer-events: none;
    display: none;
    will-change: transform;
  }

  .ink-annot-ring[data-visible='true'] {
    display: block;
  }

  .ink-annot-ring-dot {
    position: absolute;
    left: 50%;
    top: 50%;
    border-radius: 50%;
    transform: translate(-50%, -50%);
  }
</style>
