<script>
  /** Frameless always-on-top desktop lyrics window, driven by the main player.
   * 透明 WebView 覆盖层：字体随窗口高度缩放，边缘可拖拽调尺寸，
   * 鼠标穿透由主窗口经 set_ignore_cursor_events 控制（穿透时整窗无输入）。 */
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';

  let state = $state({ title: 'Stellaris', playing: false, line: null });
  let colors = $state({ main: '#FFFFFF', aux: '#B3C7E6' });
  let scale = $state(1);
  let rootEl = $state(null);

  const BASE_HEIGHT = 116;

  function auxiliary(line, key) {
    if (!line || /[\u3400-\u9fff]/.test(line.l || '')) return '';
    return line[key] || '';
  }

  /* 字号跟随窗口：26px 主词基于 116px 高的基准布局等比缩放 */
  function rescale() {
    if (!rootEl) return;
    scale = Math.max(0.4, rootEl.clientHeight / BASE_HEIGHT);
  }

  async function startDrag(event) {
    if (event.button !== 0 || event.target.closest('button')) return;
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().startDragging();
    } catch { /* 鼠标穿透开启时不响应拖动 */ }
  }

  async function startEdgeResize(direction) {
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().startResizeDragging(direction);
    } catch { /* 不支持的平台上静默降级为仅拖动 */ }
  }

  function edgeDown(event, direction) {
    if (event.button !== 0) return;
    event.stopPropagation();
    void startEdgeResize(direction);
  }

  async function closeWindow() {
    const [{ emit }, { getCurrentWebviewWindow }] = await Promise.all([
      import('@tauri-apps/api/event'),
      import('@tauri-apps/api/webviewWindow'),
    ]);
    await emit('desktop-lyrics-close-request');
    await getCurrentWebviewWindow().close();
  }

  onMount(() => {
    let disposers = [];
    const track = (dispose) => disposers.push(dispose);
    import('@tauri-apps/api/event')
      .then(({ listen }) => Promise.all([
        listen('desktop-lyrics-update', (event) => {
          state = { title: 'Stellaris', playing: false, line: null, ...event.payload };
        }),
        listen('desktop-lyrics-settings', (event) => {
          const payload = event.payload || {};
          if (/^#[0-9a-f]{6}$/i.test(payload.textColor || '')) colors.main = payload.textColor.toUpperCase();
          if (/^#[0-9a-f]{6}$/i.test(payload.auxColor || '')) colors.aux = payload.auxColor.toUpperCase();
        }),
        emit('desktop-lyrics-ready'),
      ]))
      .then((results) => { results.forEach(track); })
      .catch(() => {});
    const observer = new ResizeObserver(() => rescale());
    if (rootEl) observer.observe(rootEl);
    rescale();
    return () => {
      disposers.forEach((dispose) => dispose?.());
      observer.disconnect();
    };
  });
</script>

<svelte:head>
  <style>
    html, body, #app { margin: 0; background: transparent !important; overflow: hidden; }
  </style>
</svelte:head>

<main
  class="desktop-lyrics"
  data-tauri-drag-region
  onpointerdown={startDrag}
  bind:this={rootEl}
  style="--lyrics-scale:{scale}; --lyrics-main:{colors.main}; --lyrics-aux:{colors.aux};"
>
  <div class="lyrics-content" class:playing={state.playing} data-tauri-drag-region aria-live="polite">
    <div class="original" data-tauri-drag-region>{state.line?.l || state.title}</div>
    {#if auxiliary(state.line, 'tr')}
      <div class="auxiliary" data-tauri-drag-region>{auxiliary(state.line, 'tr')}</div>
    {/if}
    {#if auxiliary(state.line, 'ro')}
      <div class="auxiliary romanized" data-tauri-drag-region>{auxiliary(state.line, 'ro')}</div>
    {/if}
  </div>
  <button class="close-button" aria-label="关闭桌面歌词" onclick={closeWindow}>
    <Icon name="close" size={18} color="rgba(255,255,255,.72)" />
  </button>
  <div class="edge edge-n" onpointerdown={(e) => edgeDown(e, 'North')}></div>
  <div class="edge edge-s" onpointerdown={(e) => edgeDown(e, 'South')}></div>
  <div class="edge edge-e" onpointerdown={(e) => edgeDown(e, 'East')}></div>
  <div class="edge edge-w" onpointerdown={(e) => edgeDown(e, 'West')}></div>
</main>

<style>
  .desktop-lyrics {
    width: 100vw;
    height: 100vh;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 10px 24px;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--lyrics-main, #fff);
    cursor: move;
    user-select: none;
  }
  .lyrics-content { flex: 1; min-width: 0; text-align: center; text-shadow: 0 1px 3px rgb(0 0 0 / 0.95), 0 0 12px rgb(0 0 0 / 0.85); }
  .original { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: calc(22px * var(--lyrics-scale)); line-height: calc(31px * var(--lyrics-scale)); font-weight: 700; letter-spacing: .02em; }
  .auxiliary { margin-top: 1px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--lyrics-aux, #b3c7e6); font-size: calc(12px * var(--lyrics-scale)); line-height: calc(17px * var(--lyrics-scale)); }
  .romanized { opacity: .72; font-size: calc(11px * var(--lyrics-scale)); }
  .close-button { width: calc(32px * var(--lyrics-scale)); height: calc(32px * var(--lyrics-scale)); flex: 0 0 calc(32px * var(--lyrics-scale)); display: grid; place-items: center; border: 0; border-radius: 50%; background: transparent; cursor: pointer; }
  .close-button:hover { background: rgb(255 255 255 / 0.12); }
  /* 边缘拖拽条：8px 命中区，贴合四边 */
  .edge { position: fixed; z-index: 2; }
  .edge-n { top: 0; left: 0; right: 0; height: 8px; cursor: n-resize; }
  .edge-s { bottom: 0; left: 0; right: 0; height: 8px; cursor: s-resize; }
  .edge-w { top: 0; bottom: 0; left: 0; width: 8px; cursor: w-resize; }
  .edge-e { top: 0; bottom: 0; right: 0; width: 8px; cursor: e-resize; }
</style>
