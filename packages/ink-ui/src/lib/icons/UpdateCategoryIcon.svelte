<script>
  /**
   * 업데이트 내역 4종 다층 옵티컬 글래스 주얼 아이콘 (`feature` · `polish` · `speed` · `fix`).
   * Apple Continuous Superellipse 유리 웰 + 포켓 굴절광 + 듀오톤 기하학 백플레이트 + 1.3px 광학 글리프.
   * `<defs>` ID는 인스턴스 고유 접두사를 붙여 다중 렌더 충돌을 막는다.
   *
   * @type {{
   *   category?: 'feature' | 'polish' | 'speed' | 'fix' | string,
   *   uid?: string,
   *   size?: number,
   * }}
   */
  let {
    category = 'feature',
    uid = '0',
    size = 28,
  } = $props();

  const SQUIRCLE =
    'M14 1.2 C24.2 1.2 26.8 3.8 26.8 14 C26.8 24.2 24.2 26.8 14 26.8 C3.8 26.8 1.2 24.2 1.2 14 C1.2 3.8 3.8 1.2 14 1.2 Z';
  const SQUIRCLE_INNER =
    'M14 2.1 C23.5 2.1 25.9 4.5 25.9 14 C25.9 23.5 23.5 25.9 14 25.9 C4.5 25.9 2.1 23.5 2.1 14 C2.1 4.5 4.5 2.1 14 2.1 Z';

  let normCat = $derived(
    category === 'feature' || category === 'polish' || category === 'speed' || category === 'fix'
      ? category
      : 'polish',
  );
  let p = $derived(`ink-uj-${uid}-${normCat}`);
</script>

<svg
  class="ink-upd-jewel"
  data-cat={normCat}
  width={size}
  height={size}
  viewBox="0 0 28 28"
  fill="none"
  aria-hidden="true"
>
  <defs>
    <linearGradient id="{p}-well" x1="14" y1="1.2" x2="14" y2="26.8" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="var(--ink-upd-jewel-well-top)" />
      <stop offset="52%" stop-color="var(--ink-upd-jewel-well-mid)" />
      <stop offset="100%" stop-color="var(--ink-upd-jewel-well-bot)" />
    </linearGradient>
    <linearGradient id="{p}-rim" x1="14" y1="1.2" x2="14" y2="26.8" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="var(--ink-upd-jewel-rim-top)" />
      <stop offset="100%" stop-color="var(--ink-upd-jewel-rim-bot)" />
    </linearGradient>
    <radialGradient id="{p}-glow" cx="14" cy="14.2" r="10.5" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="var(--j-glow)" stop-opacity="var(--j-glow-op)" />
      <stop offset="100%" stop-color="var(--j-glow)" stop-opacity="0" />
    </radialGradient>
  </defs>

  <path d={SQUIRCLE} fill="url(#{p}-well)" stroke="url(#{p}-rim)" stroke-width="1" />
  <path d={SQUIRCLE_INNER} fill="url(#{p}-glow)" />
  <path d="M6.4 2.3 C10.4 1.95 17.6 1.95 21.6 2.3" stroke="var(--ink-upd-jewel-spec)" stroke-width="0.9" stroke-linecap="round" />

  {#if normCat === 'feature'}
    <path
      d="M12.8 6.8 C13.3 11.2 14.2 12.1 18.6 12.6 C14.2 13.1 13.3 14.0 12.8 18.4 C12.3 14.0 11.4 13.1 7.0 12.6 C11.4 12.1 12.3 11.2 12.8 6.8 Z"
      fill="var(--j-plate)"
      stroke="var(--j-stroke)"
      stroke-width="1.3"
      stroke-linejoin="round"
    />
    <path d="M12.8 9.9 V15.3 M10.1 12.6 H15.5" stroke="var(--j-stroke)" stroke-width="0.85" stroke-opacity="0.45" stroke-linecap="round" />
    <circle cx="12.8" cy="12.6" r="1.35" fill="var(--j-accent)" />
    <path
      d="M19.3 14.5 C19.55 16.5 20.0 16.95 22.0 17.2 C20.0 17.45 19.55 17.9 19.3 19.9 C19.05 17.9 18.6 17.45 16.6 17.2 C18.6 16.95 19.05 16.5 19.3 14.5 Z"
      fill="var(--j-accent)"
      fill-opacity="0.94"
    />
    <circle cx="8.4" cy="19.0" r="0.95" fill="var(--j-stroke)" fill-opacity="0.44" />
  {:else if normCat === 'polish'}
    <path
      d="M14 6.2 L18.5 12.9 L16.5 18.8 H11.5 L9.5 12.9 Z"
      fill="var(--j-plate)"
      stroke="var(--j-stroke)"
      stroke-width="1.3"
      stroke-linejoin="round"
    />
    <rect x="10.7" y="18.8" width="6.6" height="2.4" rx="0.9" fill="var(--j-plate)" stroke="var(--j-stroke)" stroke-width="1.15" />
    <path d="M14 6.6 V12.1" stroke="var(--j-stroke)" stroke-width="1.2" stroke-linecap="round" />
    <circle cx="14" cy="13.4" r="1.4" fill="var(--j-accent)" />
    <circle cx="13.65" cy="13.05" r="0.45" fill="var(--j-spec)" fill-opacity="0.9" />
  {:else if normCat === 'speed'}
    <circle cx="14" cy="14.5" r="6.1" fill="var(--j-plate)" />
    <path d="M9.6 18.9 A6.2 6.2 0 1 1 18.4 18.9" fill="none" stroke="var(--j-stroke)" stroke-width="1.3" stroke-linecap="round" />
    <path d="M14 8.3 V10.0 M20.2 14.5 H18.5 M7.8 14.5 H9.5" stroke="var(--j-stroke)" stroke-width="1.1" stroke-linecap="round" stroke-opacity="0.68" />
    <path d="M14 14.5 L18.0 10.5" stroke="var(--j-accent)" stroke-width="1.6" stroke-linecap="round" />
    <circle cx="14" cy="14.5" r="1.65" fill="var(--j-stroke)" />
    <circle cx="14" cy="14.5" r="0.55" fill="var(--j-spec)" />
  {:else}
    <polygon
      points="11.2,7.1 16.8,7.1 20.9,11.2 20.9,16.8 16.8,20.9 11.2,20.9 7.1,16.8 7.1,11.2"
      fill="var(--j-plate)"
      stroke="var(--j-stroke)"
      stroke-width="1.28"
      stroke-linejoin="round"
    />
    <circle cx="14" cy="14" r="4.9" stroke="var(--j-stroke)" stroke-width="0.7" stroke-opacity="0.3" />
    <path d="M11.1 14.2 L13.15 16.25 L17.1 11.9" fill="none" stroke="var(--j-stroke)" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" />
    <circle cx="14" cy="9.1" r="0.85" fill="var(--j-accent)" />
  {/if}
</svg>

<style>
  .ink-upd-jewel {
    flex: none;
    display: block;
    --j-glow-op: var(--ink-upd-j-glow-op);
  }

  .ink-upd-jewel[data-cat='feature'] {
    --j-glow: var(--ink-upd-j-feature-glow);
    --j-plate: var(--ink-upd-j-feature-plate);
    --j-stroke: var(--ink-upd-j-feature-stroke);
    --j-accent: var(--ink-upd-j-feature-accent);
    --j-spec: var(--ink-upd-j-feature-spec);
  }

  .ink-upd-jewel[data-cat='polish'] {
    --j-glow: var(--ink-upd-j-polish-glow);
    --j-plate: var(--ink-upd-j-polish-plate);
    --j-stroke: var(--ink-upd-j-polish-stroke);
    --j-accent: var(--ink-upd-j-polish-accent);
    --j-spec: var(--ink-upd-j-polish-spec);
  }

  .ink-upd-jewel[data-cat='speed'] {
    --j-glow: var(--ink-upd-j-speed-glow);
    --j-plate: var(--ink-upd-j-speed-plate);
    --j-stroke: var(--ink-upd-j-speed-stroke);
    --j-accent: var(--ink-upd-j-speed-accent);
    --j-spec: var(--ink-upd-j-speed-spec);
  }

  .ink-upd-jewel[data-cat='fix'] {
    --j-glow: var(--ink-upd-j-fix-glow);
    --j-plate: var(--ink-upd-j-fix-plate);
    --j-stroke: var(--ink-upd-j-fix-stroke);
    --j-accent: var(--ink-upd-j-fix-accent);
    --j-spec: var(--ink-upd-j-fix-spec);
  }
</style>
