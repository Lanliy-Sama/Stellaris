<script>
  /** Frameless always-on-top desktop lyrics window, driven by the main player.
   * 透明 WebView 覆盖层：字体随窗口高度缩放，边缘可拖拽调尺寸。
   * 单击歌词区弹出底部控制条（上一首/播放暂停/下一首/播放模式），
   * 控制动作经 desktop-lyrics-control 事件交回主窗口的 BgmPlayer 执行；
   * 拖动 = 按住后位移超过阈值调 startDragging，原地位移不足判为单击。 */
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import KaraokeLine from './KaraokeLine.svelte';

  let state = $state({ title: 'Stellaris', playing: false, mode: 'sequence', line: null, position: 0 });
  let colors = $state({ main: '#FFFFFF', aux: '#B3C7E6' });
  let scale = $state(1);
  let rootEl = $state(null);
  let clickThrough = $state(false);
  let controlsVisible = $state(false);

  const BASE_HEIGHT = 116;
  const MODE_LABELS = { loop: '单曲循环', random: '列表随机', sequence: '列表顺序' };
  const MODE_ICONS = { loop: 'repeat_one', random: 'shuffle', sequence: 'repeat' };

  let gestureX = 0;
  let gestureY = 0;
  let gestureHeld = false;
  let gestureDragging = false;
  let barTimer = 0;

  function auxiliary(line, key) {
    if (!line || /[\u3400-\u9fff]/.test(line.l || '')) return '';
    return line[key] || '';
  }

  /* 字号跟随窗口：26px 主词基于 116px 高的基准布局等比缩放 */
  function rescale() {
    if (!rootEl) return;
    scale = Math.max(0.4, rootEl.clientHeight / BASE_HEIGHT);
  }

  function scheduleBarHide() {
    clearTimeout(barTimer);
    barTimer = setTimeout(() => (controlsVisible = false), 5000);
  }

  function toggleControls() {
    if (clickThrough) return;
    controlsVisible = !controlsVisible;
    if (controlsVisible) scheduleBarHide();
    else clearTimeout(barTimer);
  }

  /* 按下记录起点；移动超阈值进入系统拖动；原位松开 = 单击切换控制条 */
  function onPointerDown(event) {
    if (event.button !== 0) return;
    if (event.target.closest('.close-button') || event.target.closest('.edge') || event.target.closest('.control-bar')) return;
    gestureX = event.clientX;
    gestureY = event.clientY;
    gestureHeld = true;
    gestureDragging = false;
  }

  async function onPointerMove(event) {
    if (!gestureHeld || gestureDragging) return;
    if (Math.abs(event.clientX - gestureX) < 8 && Math.abs(event.clientY - gestureY) < 8) return;
    gestureDragging = true;
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().startDragging();
    } catch { /* 穿透或不支持时忽略 */ }
  }

  function onPointerUp() {
    if (!gestureHeld) return;
    gestureHeld = false;
    if (!gestureDragging) toggleControls();
  }

  async function sendControl(action) {
    try {
      const { emit } = await import('@tauri-apps/api/event');
      await emit('desktop-lyrics-control', { action });
    } catch { /* 事件系统不可用时忽略 */ }
    scheduleBarHide();
  }

  async function startEdgeResize(event, direction) {
    if (event.button !== 0) return;
    event.stopPropagation();
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().startResizeDragging(direction);
    } catch { /* 不支持的平台上静默降级为仅拖动 */ }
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
          state = { title: 'Stellaris', playing: false, mode: 'sequence', line: null, position: 0, ...event.payload };
        }),
        listen('desktop-lyrics-position', (event) => {
          state.position = event.payload?.position || 0;
        }),
        listen('desktop-lyrics-settings', (event) => {
          const payload = event.payload || {};
          if (/^#[0-9a-f]{6}$/i.test(payload.textColor || '')) colors.main = payload.textColor.toUpperCase();
          if (/^#[0-9a-f]{6}$/i.test(payload.auxColor || '')) colors.aux = payload.auxColor.toUpperCase();
          if (typeof payload.clickThrough === 'boolean') {
            clickThrough = payload.clickThrough;
            if (clickThrough) {
              controlsVisible = false;
              clearTimeout(barTimer);
            }
          }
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
      clearTimeout(barTimer);
    };
  });
</script>

<svelte:head>
  <style>
    html, body, #app { margin: 0; background: transparent !important; overflow: hidden; }
  </style>
</svelte:head>

<svelte:window onpointerup={() => onPointerUp()} />

<main
  class="desktop-lyrics"
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  bind:this={rootEl}
  style="--lyrics-scale:{scale}; --lyrics-main:{colors.main}; --lyrics-aux:{colors.aux};"
>
  <div class="lyrics-content" class:playing={state.playing} aria-live="polite">
    <div class="original">
      {#if state.line?.words?.length}
        <KaraokeLine line={state.line} position={state.position} mode="active" />
      {:else}
        {state.line?.l || state.title}
      {/if}
    </div>
    {#if auxiliary(state.line, 'tr')}
      <div class="auxiliary">{auxiliary(state.line, 'tr')}</div>
    {/if}
    {#if auxiliary(state.line, 'ro')}
      <div class="auxiliary romanized">{auxiliary(state.line, 'ro')}</div>
    {/if}
  </div>
  <button class="close-button" aria-label="关闭桌面歌词" onclick={closeWindow}>
    <Icon name="close" size={18} color="rgba(255,255,255,.72)" />
  </button>
  {#if controlsVisible && !clickThrough}
    <div
      class="control-bar"
      onpointerdown={(e) => e.stopPropagation()}
      onclick={(e) => e.stopPropagation()}
    >
      <button class="bar-btn" title="上一首" aria-label="上一首" onclick={() => sendControl('previous')}>
        <Icon name="skip_previous" size={20} />
      </button>
      <button class="bar-btn primary" title={state.playing ? '暂停' : '播放'} aria-label={state.playing ? '暂停' : '播放'} onclick={() => sendControl('toggle')}>
        <Icon name={state.playing ? 'pause' : 'play_arrow'} size={22} />
      </button>
      <button class="bar-btn" title="下一首" aria-label="下一首" onclick={() => sendControl('next')}>
        <Icon name="skip_next" size={20} />
      </button>
      <button class="bar-btn" title={MODE_LABELS[state.mode] || '列表顺序'} aria-label={MODE_LABELS[state.mode] || '列表顺序'} onclick={() => sendControl('mode')}>
        <Icon name={MODE_ICONS[state.mode] || 'repeat'} size={18} />
      </button>
    </div>
  {/if}
  <div class="edge edge-n" onpointerdown={(e) => startEdgeResize(e, 'North')}></div>
  <div class="edge edge-s" onpointerdown={(e) => startEdgeResize(e, 'South')}></div>
  <div class="edge edge-e" onpointerdown={(e) => startEdgeResize(e, 'East')}></div>
  <div class="edge edge-w" onpointerdown={(e) => startEdgeResize(e, 'West')}></div>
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
  /* 四边拉伸命中区：8px，贴合窗口边缘 */
  .edge { position: fixed; z-index: 2; }
  .edge-n { top: 0; left: 0; right: 0; height: 8px; cursor: n-resize; }
  .edge-s { bottom: 0; left: 0; right: 0; height: 8px; cursor: s-resize; }
  .edge-w { top: 0; bottom: 0; left: 0; width: 8px; cursor: w-resize; }
  .edge-e { top: 0; bottom: 0; right: 0; width: 8px; cursor: e-resize; }
  /* 底部控制条：单击歌词区弹出，5 秒无操作自动收起 */
  .control-bar {
    position: fixed;
    left: 50%;
    bottom: 6px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px 10px;
    border-radius: 999px;
    background: rgb(24 24 27 / 0.94);
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.4), inset 0 0 0 1px rgb(255 255 255 / 0.1);
    backdrop-filter: blur(14px) saturate(1.35);
    cursor: default;
    z-index: 5;
  }
  .bar-btn {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: rgb(255 255 255 / 0.85);
    cursor: pointer;
  }
  .bar-btn:hover { background: rgb(255 255 255 / 0.14); color: #fff; }
  .bar-btn.primary { width: 40px; height: 40px; color: #fff; }
</style>
