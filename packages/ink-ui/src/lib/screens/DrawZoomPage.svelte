<script>
  import DrawBoardPage from './DrawBoardPage.svelte';

  /**
   * 하위 호환용 래퍼 — v5에서 그리기·칠판(`DrawBoardPage`)과 확대(`ZoomPage`)가 분리되었다.
   * @type {{ client: any }}
   */
  let { client } = $props();
</script>

<DrawBoardPage {client} />
