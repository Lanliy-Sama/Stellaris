<script>
  /** 统一灵动岛：歌词、音量反馈与播放控制共享同一个居中容器。
   * Ctrl+↑/↓ 只在歌词岛尾部展开音量条；暂停后仍保留岛屿以便恢复播放。
   * 岛屿常驻 DOM：显隐走 opacity/scale 过渡，宽度由 rAF 弹簧驱动，
   * 歌词换行或展开控制行时都会带一点过冲再回落，形成 Q 弹的伸缩感。 */
  import { onMount } from 'svelte';
  import { sm } from '../../services/ServiceManager.svelte';
  import {
    bgmPosition,
    bgmPrevious,
    bgmNext,
    bgmToggleAny,
  } from '../../services/BgmPlayer.svelte';
  import { isTauri } from '../../utils/Platform.svelte';
  import { voiceService } from '../../services/VoiceService.svelte';
  import FullscreenLyricsPage from './FullscreenLyricsPage.svelte';
  import { pushPage } from '../../router/PageRouter.svelte';
  import { t } from '../../i18n/I18n.svelte';
  import KaraokeLine from './KaraokeLine.svelte';

  let lineIdx = $state(-1);
  let clockMs = $state(0); // 逐字高亮时钟（audio.currentTime 非响应式，由 interval 驱动）
  let expanded = $state(false);
  let volumeVisible = $state(false);
  let volumeTimer = 0;
  let clickTimer = 0;

  const invitation = $derived(sm.appSettingsState.experimentalFeatures ? voiceService.invites[0] || null : null);
  const hasTrack = $derived(!!sm.bgmState.onlineTrack || !!sm.bgmState.trackId);
  const active = $derived(sm.bgmState.lyricCapsuleEnabled && hasTrack);
  const lines = $derived(sm.bgmState.lyricLines || []);
  const label = $derived.by(() => {
    const track = sm.bgmState.onlineTrack;
    if (track) {
      const artists = track.artists?.join(' / ') || track.artist || '';
      return track.title + (artists ? ' · ' + artists : '');
    }
    const local = sm.bgmState.tracks.find((x) => x.trackId === sm.bgmState.trackId);
    return local ? local.name : '';
  });

  const modeLabel = $derived(sm.bgmState.playbackMode === 'random' ? t('mode_random') : sm.bgmState.playbackMode === 'loop' ? t('mode_loop') : t('mode_sequence'));
  const modeIcon = $derived(sm.bgmState.playbackMode === 'random' ? 'shuffle' : sm.bgmState.playbackMode === 'loop' ? 'repeat_one' : 'repeat');

  function cyclePlaybackMode() {
    const next = sm.bgmState.playbackMode === 'sequence' ? 'random' : sm.bgmState.playbackMode === 'random' ? 'loop' : 'sequence';
    sm.updatePlaybackMode(next);
  }

  $effect(() => {
    const track = sm.bgmState.onlineTrack;
    lineIdx = -1;
    expanded = false;
    if (!track) {
      sm.bgmState.lyricLines = null;
      sm.bgmState.lyricFound = false;
      return;
    }
    if (track.sharedStream) {
      sm.bgmState.lyricLines = track.sharedLyrics?.length ? track.sharedLyrics : null;
      sm.bgmState.lyricFound = !!track.sharedLyrics?.length;
      return;
    }
    if (!isTauri()) return;
    let dead = false;
    (async () => {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const res = await invoke('music_lyrics', {
          platform: track.platform,
          key: track.key,
          track,
        });
        if (dead) return;
        sm.bgmState.lyricLines = res?.lines?.length ? res.lines : null;
        sm.bgmState.lyricFound = !!res?.found;
      } catch (e) {
        if (!dead) {
          sm.bgmState.lyricLines = null;
          sm.bgmState.lyricFound = false;
          sm.pushLog(`[歌词] ${track.title || track.key}: ${e?.message || e}`);
        }
      }
    })();
    return () => {
      dead = true;
    };
  });

  function syncDesktopLyrics() {
    if (!sm.bgmState.desktopLyricsEnabled) return;
    const line = lineIdx >= 0 && lineIdx < lines.length ? lines[lineIdx] : null;
    const pos = bgmPosition() * 1000;
    import('@tauri-apps/api/event')
      .then(({ emit }) => emit('desktop-lyrics-update', {
        title: label,
        playing: sm.bgmState.playing,
        mode: sm.bgmState.playbackMode,
        position: pos,
        line: line ? { l: line.l, tr: line.tr || '', ro: line.ro || '', words: line.words || null } : null,
      }))
      .catch(() => {});
  }

  /* 桌面歌词逐字时钟：仅播放中且有逐字数据时以 ~16fps 推送位置 */
  $effect(() => {
    if (!sm.bgmState.desktopLyricsEnabled || !sm.bgmState.playing || !currentLineObj?.words?.length) return;
    const timer = setInterval(() => {
      import('@tauri-apps/api/event')
        .then(({ emit }) => emit('desktop-lyrics-position', { position: bgmPosition() * 1000 }))
        .catch(() => {});
    }, 60);
    return () => clearInterval(timer);
  });

  function tick() {
    if (!lines.length) {
      lineIdx = -1;
      syncDesktopLyrics();
      return;
    }
    const pos = bgmPosition() * 1000;
    clockMs = pos;
    let low = 0;
    let high = lines.length;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (lines[mid].t <= pos) low = mid + 1;
      else high = mid;
    }
    const idx = low - 1;
    if (idx !== lineIdx) lineIdx = idx;
    syncDesktopLyrics();
  }

  $effect(() => {
    void lines.length;
    void sm.bgmState.desktopLyricsEnabled;
    tick();
  });

  /* 播放状态/播放模式变化也要同步到桌面歌词（暂停后 250ms 轮询已停） */
  $effect(() => {
    void sm.bgmState.playing;
    void sm.bgmState.playbackMode;
    if (!sm.bgmState.desktopLyricsEnabled) return;
    syncDesktopLyrics();
  });

  $effect(() => {
    if (!sm.bgmState.playing) return;
    const timer = setInterval(tick, 250);
    return () => clearInterval(timer);
  });

  /* 逐字高亮时钟：有 words 时 50ms 刷新，逐字过渡才顺滑 */
  $effect(() => {
    if (!sm.bgmState.playing || !currentLineObj?.words?.length) return;
    const timer = setInterval(() => { clockMs = bgmPosition() * 1000; }, 50);
    return () => clearInterval(timer);
  });

  $effect(() => {
    const pulse = sm.bgmState.volumePulse;
    if (!pulse) return;
    volumeVisible = true;
    expanded = false;
    clearTimeout(volumeTimer);
    volumeTimer = setTimeout(() => (volumeVisible = false), 1600);
  });

  $effect(() => {
    if (sm.appSettingsState.experimentalFeatures) voiceService.start();
  });

  const currentLine = $derived(lineIdx >= 0 && lineIdx < lines.length ? lines[lineIdx].l : '');
  const currentLineObj = $derived(lineIdx >= 0 && lineIdx < lines.length ? lines[lineIdx] : null);
  const karaokePos = $derived(clockMs);
  const show = $derived(!sm.bgmState.lyricsFullScreen && (!!invitation || volumeVisible || (active && label !== '')));
  const controlsVisible = $derived(expanded && active && !invitation && !volumeVisible);

  /* 自然宽度测量：内容层 width:max-content + flex:0 0 auto，
     尺寸只由文字与可见行决定，不受外层 width 影响 —— 观察它不会形成反馈回路。
     分别测「主行」与「含控制行的整体」，按展开态取目标宽度。 */
  let innerEl = $state(null);
  let mainEl = $state(null);
  let mainWidth = $state(0);
  let fullWidth = $state(0);
  let layoutLimit = $state(760);

  const targetWidth = $derived(
    controlsVisible
      ? Math.min(Math.max(fullWidth, mainWidth), layoutLimit)
      : Math.min(mainWidth || fullWidth, layoutLimit)
  );

  let capsuleWidth = $state(0);
  const STIFFNESS = 260; /* 刚度：越大越快，Q 弹感越紧 */
  const DAMPING = 26; /* 阻尼：ζ≈0.81，约 1.3% 过冲后迅速收敛 */
  let springValue = 0;
  let springVelocity = 0;
  let springLast = 0;
  let springFrame = 0;
  const reducedMotion = typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  function stepSpring(now) {
    springFrame = 0;
    const dt = Math.min(0.05, Math.max(0.001, (now - springLast) / 1000));
    springLast = now;
    const target = targetWidth;
    // 半隐式欧拉（质量=1）：先积分速度再积分位置，避免弹簧发散抖动
    springVelocity += (STIFFNESS * (target - springValue) - DAMPING * springVelocity) * dt;
    springValue += springVelocity * dt;
    if (Math.abs(target - springValue) < 0.35 && Math.abs(springVelocity) < 4) {
      springValue = target;
      springVelocity = 0;
      capsuleWidth = target;
      return;
    }
    capsuleWidth = springValue;
    springFrame = requestAnimationFrame(stepSpring);
  }

  function startSpring() {
    if (reducedMotion) {
      springValue = targetWidth;
      springVelocity = 0;
      capsuleWidth = targetWidth;
      return;
    }
    // 收起时不做看不见的动画：直接吸附到新目标，下次展开从正确尺寸开始
    if (!show) {
      cancelAnimationFrame(springFrame);
      springFrame = 0;
      springValue = targetWidth;
      springVelocity = 0;
    }
    if (springFrame) return;
    // 首帧：还没有测量值（或刚从宽 0 开始），直接就位，避免从 0 撑开的怪动画
    if (!springValue && targetWidth) {
      springValue = targetWidth;
      springVelocity = 0;
      capsuleWidth = targetWidth;
      return;
    }
    springLast = performance.now();
    springFrame = requestAnimationFrame(stepSpring);
  }

  $effect(() => {
    void targetWidth;
    void show;
    startSpring();
  });

  function measureLimit() {
    if (typeof window === 'undefined') return;
    layoutLimit = Math.min(760, Math.max(240, window.innerWidth * 0.94));
  }

  function syncWidth() {
    if (innerEl) {
      const w = Math.ceil(innerEl.getBoundingClientRect().width);
      if (w > 0 && w !== fullWidth) fullWidth = w;
    }
    if (mainEl) {
      const w = Math.ceil(mainEl.getBoundingClientRect().width);
      if (w > 0 && w !== mainWidth) mainWidth = w;
    }
  }

  onMount(() => {
    let unlistenDesktop = null;
    let observer = null;
    measureLimit();
    // 隐藏时也保持测量：宽度始终等于自然内容，展开瞬间不会从错误尺寸弹开
    syncWidth();
    if (typeof ResizeObserver !== 'undefined') {
      observer = new ResizeObserver(() => syncWidth());
      if (innerEl) observer.observe(innerEl);
      if (mainEl) observer.observe(mainEl);
    }
    const onResize = () => {
      measureLimit();
      syncWidth();
    };
    window.addEventListener('resize', onResize);
    import('@tauri-apps/api/event')
      .then(({ listen }) => Promise.all([
        listen('desktop-lyrics-close-request', () => sm.updateDesktopLyricsEnabled(false)),
        listen('desktop-lyrics-control', (event) => {
          const action = event.payload?.action;
          if (action === 'toggle') bgmToggleAny();
          else if (action === 'next') bgmNext();
          else if (action === 'previous') bgmPrevious();
          else if (action === 'mode') {
            const next = sm.bgmState.playbackMode === 'sequence'
              ? 'random'
              : sm.bgmState.playbackMode === 'random'
                ? 'loop'
                : 'sequence';
            sm.updatePlaybackMode(next);
          }
        }),
      ]))
      .then((results) => { unlistenDesktop = () => results.forEach((dispose) => dispose?.()); })
      .catch(() => {});
    return () => {
      cancelAnimationFrame(springFrame);
      clearTimeout(volumeTimer);
      clearTimeout(clickTimer);
      window.removeEventListener('resize', onResize);
      observer?.disconnect();
      unlistenDesktop?.();
    };
  });

  // 歌词换行（同宽换字）不一定触发尺寸变化，切换后补测一帧。
  $effect(() => {
    void currentLine;
    void label;
    void controlsVisible;
    void volumeVisible;
    const id = requestAnimationFrame(syncWidth);
    return () => cancelAnimationFrame(id);
  });

  function toggleExpanded() {
    if (invitation) return;
    if (active && !volumeVisible) expanded = !expanded;
    else if (active) {
      volumeVisible = false;
      expanded = true;
    }
  }

  function onCapsuleClick() {
    if (invitation) return;
    clearTimeout(clickTimer);
    clickTimer = setTimeout(toggleExpanded, 230);
  }

  function openFullscreenLyrics() {
    clearTimeout(clickTimer);
    expanded = false;
    volumeVisible = false;
    pushPage(FullscreenLyricsPage);
  }

  async function acceptCurrentInvite() {
    if (!invitation) return;
    try {
      await voiceService.acceptInvite(invitation);
    } catch {
      // 具体错误保留在 voiceService.error，房间语音面板中可见。
    }
  }
</script>

<div
  class="lyric-capsule"
  class:open={show}
  class:expanded
  class:volume-visible={volumeVisible}
  role={active && !invitation ? 'button' : 'status'}
  tabindex={show && active && !invitation ? 0 : -1}
  aria-hidden={!show}
  aria-expanded={show && expanded}
  aria-label={invitation ? '语音频道邀请' : active ? '展开音乐控制' : '背景音乐音量'}
  style:width={capsuleWidth ? `${capsuleWidth}px` : null}
  onclick={onCapsuleClick}
  ondblclick={openFullscreenLyrics}
  onkeydown={(e) => {
    if (active && (e.key === 'Enter' || e.key === ' ')) {
      e.preventDefault();
      toggleExpanded();
    }
  }}
>
  <div class="capsule-inner" bind:this={innerEl}>
    <div class="capsule-main" bind:this={mainEl}>
      {#if invitation}
        <span class="ms filled lyr-note">podcasts</span>
        <div class="lyr-body invite-body">
          <div class="lyr-line">{invitation.channel.ownerName} 邀请你加入语音</div>
          <div class="lyr-track">{invitation.channel.name} · 5 分钟内有效</div>
        </div>
        <div class="invite-actions" onclick={(e) => e.stopPropagation()}>
          <button class="invite-btn accept" onclick={acceptCurrentInvite}>加入</button>
          <button class="invite-btn" onclick={() => voiceService.declineInvite(invitation.id)}>忽略</button>
        </div>
      {:else}
        {#if active}
          <span class="ms filled lyr-note">{sm.bgmState.playing ? 'graphic_eq' : 'music_note'}</span>
          <div class="lyr-body">
            {#if currentLineObj}
              <div class="lyr-line">
                {#if currentLineObj.words?.length}
                  <KaraokeLine line={currentLineObj} position={karaokePos} mode="active" />
                {:else}
                  {currentLine}
                {/if}
              </div>
              <div class="lyr-track">{label}</div>
            {:else}
              <div class="lyr-line">{label || '　'}</div>
              <div class="lyr-track">{sm.bgmState.playing ? '正在播放' : '已暂停 · 单击展开控制'}</div>
            {/if}
          </div>
        {/if}
        <div class="lyr-volume" class:visible={volumeVisible} aria-hidden={!volumeVisible}>
          <span class="ms filled volume-icon">
            {sm.bgmState.volume === 0 ? 'volume_off' : sm.bgmState.volumeDelta >= 0 ? 'volume_up' : 'volume_down'}
          </span>
          <div class="volume-track">
            <div class="volume-fill" style="width:{sm.bgmState.volume}%"></div>
          </div>
          <span class="volume-num">{sm.bgmState.volume}</span>
        </div>
        {#if active && !volumeVisible}
          <span class="ms expand-icon">{expanded ? 'expand_less' : 'expand_more'}</span>
        {/if}
      {/if}
    </div>

    {#if active && !invitation}
      <div class="controls" class:visible={controlsVisible} aria-hidden={!controlsVisible} onclick={(e) => e.stopPropagation()}>
        <button class="control-btn" data-tip={t('previous')} aria-label={t('previous')} tabindex={controlsVisible ? 0 : -1} onclick={bgmPrevious}>
          <span class="ms filled">skip_previous</span>
        </button>
        <button class="control-btn primary" aria-label={sm.bgmState.playing ? t('pause') : t('play')} tabindex={controlsVisible ? 0 : -1} onclick={bgmToggleAny}>
          <span class="ms filled">{sm.bgmState.playing ? 'pause' : 'play_arrow'}</span>
        </button>
        <button class="control-btn" data-tip={t('next')} aria-label={t('next')} tabindex={controlsVisible ? 0 : -1} onclick={bgmNext}>
          <span class="ms filled">skip_next</span>
        </button>
        <button class="control-btn" data-tip={modeLabel} aria-label={modeLabel} tabindex={controlsVisible ? 0 : -1} onclick={cyclePlaybackMode}>
          <span class="ms filled">{modeIcon}</span>
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .lyric-capsule {
    position: fixed;
    top: 14px;
    left: 50%;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    max-width: min(760px, 94vw);
    border-radius: 999px;
    /* clip-path 在合成器上执行圆角裁切：宽度弹簧逐帧改写会触发重绘，
     * backdrop-filter 的圆角取样遮罩会滞后一帧（展开瞬间圆角消失）；
     * 叠加可插值的 inset round 裁切后，重绘竞态期间圆角仍由合成器保证 */
    clip-path: inset(0 round 999px);
    background: rgb(24 24 27 / 0.94);
    color: #ffffff;
    box-shadow: 0 5px 18px rgb(0 0 0 / 0.3), inset 0 0 0 1px rgb(255 255 255 / 0.09);
    backdrop-filter: blur(14px) saturate(1.35);
    z-index: 3500;
    cursor: pointer;
    transform-origin: top center;
    overflow: hidden;
    opacity: 0;
    transform: translate(-50%, -14px) scale(0.9);
    pointer-events: none;
    /* 宽度由 JS 弹簧逐帧写入；圆角/clip-path 必须用单调不过冲的 ease：
     * 过冲曲线（控制点>1）会让 999px→26px 过渡中途超过目标、clip-path 的
     * inset round 变负 → 圆角裁切失效，展开瞬间闪出方角。 */
    transition:
      opacity 220ms ease,
      transform 430ms cubic-bezier(0.34, 1.56, 0.64, 1),
      border-radius 300ms cubic-bezier(0.4, 0, 0.2, 1),
      clip-path 300ms cubic-bezier(0.4, 0, 0.2, 1),
      box-shadow 260ms ease;
    will-change: width, transform;
  }
  .lyric-capsule.open {
    opacity: 1;
    transform: translate(-50%, 0) scale(1);
    pointer-events: auto;
  }
  .lyric-capsule.open.expanded {
    border-radius: 26px;
    clip-path: inset(0 round 26px);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.36), inset 0 0 0 1px rgb(255 255 255 / 0.12);
  }
  /* 自然宽度排版层：宽度只由内容决定，不反向受外层约束 */
  .capsule-inner {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: max-content;
    flex: 0 0 auto;
  }
  .capsule-main {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    min-height: 38px;
    padding: 9px 14px;
    box-sizing: border-box;
    white-space: nowrap;
  }
  .lyr-note {
    font-size: 20px;
    width: 20px;
    height: 20px;
    flex-shrink: 0;
  }
  .lyr-body {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 1px;
    min-width: 0;
    max-width: min(480px, 58vw);
  }
  .lyr-line,
  .lyr-track {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: center;
  }
  .lyr-line { font-size: 14px; font-weight: 600; line-height: 18px; }
  .lyr-track { font-size: 11px; line-height: 14px; color: rgb(255 255 255 / 0.62); }
  .expand-icon { width: 18px; height: 18px; font-size: 18px; opacity: 0.65; flex-shrink: 0; }
  .invite-body { max-width: min(330px, 42vw); text-align: left; }
  .invite-body .lyr-line, .invite-body .lyr-track { text-align: left; }
  .invite-actions { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }
  .invite-btn {
    height: 30px;
    padding: 0 12px;
    border: 1px solid rgb(255 255 255 / 0.18);
    border-radius: 999px;
    background: transparent;
    color: #fff;
    cursor: pointer;
    font-size: 12px;
  }
  .invite-btn.accept { background: #fff; color: #18181b; border-color: #fff; }
  .invite-btn:active { transform: scale(0.94); }
  .lyr-volume {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 0;
    max-width: 0;
    opacity: 0;
    overflow: hidden;
    transition: width 280ms cubic-bezier(0.32, 1.32, 0.5, 1),
      max-width 280ms cubic-bezier(0.32, 1.32, 0.5, 1), opacity 160ms ease;
  }
  .lyr-volume.visible { width: 174px; max-width: 174px; opacity: 1; }
  .volume-icon { width: 20px; height: 20px; font-size: 20px; flex-shrink: 0; }
  .volume-track { width: 104px; height: 5px; border-radius: 999px; background: rgb(255 255 255 / 0.2); overflow: hidden; }
  .volume-fill { height: 100%; border-radius: inherit; background: #fff; transition: width 140ms ease; }
  .volume-num { min-width: 26px; text-align: right; font-size: 12px; font-variant-numeric: tabular-nums; }
  /* 控制行收起时高度与内边距归零，被外层 overflow 裁掉；展开时两者同时回弹 */
  .controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 22px;
    padding: 0 18px;
    max-height: 0;
    opacity: 0;
    overflow: hidden;
    pointer-events: none;
    transform: translateY(-8px) scale(0.96);
    transform-origin: top center;
    transition:
      max-height 400ms cubic-bezier(0.32, 1.32, 0.5, 1),
      padding 400ms cubic-bezier(0.32, 1.32, 0.5, 1),
      opacity 200ms ease,
      transform 380ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .controls.visible {
    max-height: 52px;
    padding: 5px 18px 2px;
    opacity: 1;
    pointer-events: auto;
    transform: none;
    transition:
      max-height 400ms cubic-bezier(0.32, 1.32, 0.5, 1),
      padding 400ms cubic-bezier(0.32, 1.32, 0.5, 1),
      opacity 140ms ease,
      transform 380ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .control-btn {
    width: 38px;
    height: 38px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 50%;
    color: #fff;
    background: transparent;
    cursor: pointer;
    flex-shrink: 0;
    opacity: 0;
    transform: translateY(6px) scale(0.9);
    transition:
      background 140ms ease,
      opacity 220ms ease,
      transform 380ms cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .controls.visible .control-btn { opacity: 1; transform: none; }
  .controls.visible .control-btn:nth-child(2) { transition-delay: 32ms; }
  .controls.visible .control-btn:nth-child(3) { transition-delay: 64ms; }
  .controls.visible .control-btn:nth-child(4) { transition-delay: 96ms; }
  .control-btn:hover { background: rgb(255 255 255 / 0.12); }
  .control-btn:active { transform: scale(0.9); }
  .control-btn.primary { background: #fff; color: #18181b; width: 42px; height: 42px; }
  .control-btn .ms { width: 25px; height: 25px; font-size: 25px; }
  @media (max-width: 480px) {
    .lyr-body { max-width: 42vw; }
    .lyr-volume.visible { width: 142px; max-width: 142px; }
    .volume-track { width: 76px; }
  }
  @media (prefers-reduced-motion: reduce) {
    .lyric-capsule, .lyr-volume, .volume-fill, .control-btn, .controls { transition: none; }
  }
</style>
