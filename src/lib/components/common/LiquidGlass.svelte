<script module>
  /**
   * 液态玻璃 v7 —— 全界面统一的光学材质系统。
   *
   * 光学计算全部在 GlassOptics.svelte（纯函数）：圆角滚边的椭圆剖面 → 法线 →
   * Snell 折射位移 → Fresnel 反射 → Beer–Lambert 吸收 → GGX 高光 → Cauchy 色散。
   * 本文件只做三件事：
   *   1. 角色表（ROLES）：声明「哪些表面是玻璃、用哪种材质、要不要透镜、什么色调」。
   *      CSS 规则由角色表生成，全应用的玻璃外观只有这一处来源。
   *   2. 光学叠层挂在伪元素上（::after，被组件占用时自动改用 ::before）：
   *      组件自己的悬停 / 选中 / 聚焦样式留在元素本体上当作「色调」，
   *      不会再把边缘的折射环、高光线、乳浊冲掉 —— 这是「全组件统一」的关键。
   *   3. 透镜引擎：按元素的真实尺寸生成折射位移贴图（Canvas，分片生成不卡帧），
   *      经 backdrop-filter: url(#滤镜) 作用到背景上，R/G/B 三通道色散折射。
   *
   * 层级约定：选择器前缀里 .liquid-glass 的重复次数即优先级（基础 2 / 角色 3 /
   * 状态 4 / 组件微调 5），与选择器里有没有 :not() 等无关，层叠结果可预测。
   * 元素上的标记一律用 data-* 属性：Svelte 更新动态 class 时不会把它们冲掉。
   *
   * 由 sm.appSettingsState.liquidGlass 开关整体启停；调试参数 ?glass=1 可强制开启。
   */
  import {
    GLASS_MATERIALS,
    buildGlassVariables,
    dispersionScales,
    lensFilter,
    lensRow,
    maxDisplacement,
  } from '../../theme/GlassOptics.svelte';
  import { isAndroid } from '../../utils/Platform.svelte';

  const EDGE_KEYS = ['t', 'b', 'l', 'r', 'tl', 'tr', 'bl', 'br'];
  const MATERIAL_KEYS = Object.keys(GLASS_MATERIALS);
  /** 磨砂之后的背景饱和度：越清澈的材质越「润」 */
  const SATURATION = { clear: 1.5, regular: 1.35, prominent: 1.25, compact: 1.3 };

  /* ==================== 色调（主题色玻璃） ==================== */
  const TINTS = {
    light: {
      primary:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-primary) 52%, rgb(255 255 255 / 0.26)), color-mix(in srgb, var(--md-primary) 66%, rgb(255 255 255 / 0.05)) 58%, color-mix(in srgb, var(--md-primary) 46%, rgb(255 255 255 / 0.16)))',
      primaryBold:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-primary) 72%, rgb(255 255 255 / 0.24)), color-mix(in srgb, var(--md-primary) 86%, rgb(255 255 255 / 0.08)) 58%, color-mix(in srgb, var(--md-primary) 68%, rgb(255 255 255 / 0.18)))',
      primarySoft:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-primary) 22%, rgb(255 255 255 / 0.44)), color-mix(in srgb, var(--md-primary) 32%, rgb(255 255 255 / 0.18)) 52%, color-mix(in srgb, var(--md-primary) 18%, rgb(255 255 255 / 0.36)))',
      secondary:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-secondary-container) 48%, rgb(255 255 255 / 0.36)), color-mix(in srgb, var(--md-secondary-container) 62%, rgb(255 255 255 / 0.1)) 58%, color-mix(in srgb, var(--md-secondary-container) 42%, rgb(255 255 255 / 0.24)))',
      secondarySoft:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-secondary-container) 34%, rgb(255 255 255 / 0.44)), color-mix(in srgb, var(--md-secondary-container) 48%, rgb(255 255 255 / 0.2)) 56%, color-mix(in srgb, var(--md-secondary-container) 30%, rgb(255 255 255 / 0.36)))',
      surface:
        'linear-gradient(160deg, color-mix(in srgb, var(--md-surface-container) 78%, rgb(255 255 255 / 0.42)), color-mix(in srgb, var(--md-surface-container) 84%, rgb(255 255 255 / 0.22)) 55%, color-mix(in srgb, var(--md-surface-container) 80%, rgb(255 255 255 / 0.32)))',
    },
    dark: {
      primary:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-primary) 44%, rgb(22 24 32 / 0.55)), color-mix(in srgb, var(--md-primary) 60%, rgb(12 14 20 / 0.62)) 58%, color-mix(in srgb, var(--md-primary) 38%, rgb(18 20 28 / 0.55)))',
      primaryBold:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-primary) 62%, rgb(20 22 30 / 0.52)), color-mix(in srgb, var(--md-primary) 78%, rgb(12 14 20 / 0.58)) 58%, color-mix(in srgb, var(--md-primary) 58%, rgb(16 18 26 / 0.52)))',
      primarySoft:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-primary) 26%, rgb(26 28 38 / 0.6)), color-mix(in srgb, var(--md-primary) 36%, rgb(16 18 26 / 0.66)) 52%, color-mix(in srgb, var(--md-primary) 22%, rgb(22 24 34 / 0.6)))',
      secondary:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-secondary-container) 52%, rgb(20 22 30 / 0.6)), color-mix(in srgb, var(--md-secondary-container) 66%, rgb(12 14 20 / 0.68)) 58%, color-mix(in srgb, var(--md-secondary-container) 46%, rgb(18 20 28 / 0.6)))',
      secondarySoft:
        'linear-gradient(155deg, color-mix(in srgb, var(--md-secondary-container) 38%, rgb(24 26 34 / 0.62)), color-mix(in srgb, var(--md-secondary-container) 50%, rgb(16 18 26 / 0.68)) 56%, color-mix(in srgb, var(--md-secondary-container) 34%, rgb(22 24 32 / 0.62)))',
      surface:
        'linear-gradient(160deg, color-mix(in srgb, var(--md-surface-container-high) 72%, rgb(16 18 26 / 0.6)), color-mix(in srgb, var(--md-surface-container) 78%, rgb(10 12 18 / 0.68)) 55%, color-mix(in srgb, var(--md-surface-container-high) 68%, rgb(14 16 24 / 0.62)))',
    },
  };

  /* ==================== 角色表 ====================
   * material：clear（导航层，清澈透镜）/ regular（卡片）/ prominent（浮层）/ compact（小件）
   * lens    ：是否启用折射透镜（backdrop-filter: url(#滤镜)）
   * tint    ：主题色玻璃的色调，none 为无色
   * exclude ：连着屏幕边界、不参与光学的边（l/r/t/b 的组合）
   * hover   ：是否响应悬停（提亮一档并出现镜面高光）                       */
  const ROLES = [
    /* ── 通栏 ── */
    { material: 'clear', lens: true, exclude: 'lr', selectors: ['.status-bar', '.sub-app-bar', '.bottom-nav'] },
    { material: 'clear', lens: true, exclude: 'l', selectors: ['.left-nav'] },
    /* ── 导航层：清澈透镜 ── */
    {
      material: 'clear', lens: true, tint: 'primarySoft', hover: true,
      selectors: ['.selection-pill', '.nav-items > .selection-indicator', '.md-segmented .segment-pill'],
    },
    { material: 'clear', lens: true, tint: 'primary', hover: true, selectors: ['.md-fab'] },
    /* ── 浮层：高度磨砂，保证任意内容上可读 ── */
    {
      material: 'prominent', lens: true, tint: 'surface',
      selectors: [
        '.md-dialog', '.settings-dialog', '.reorder-dialog', '.share-dialog', '.bottom-sheet',
        '.reorder-sheet', '.lan-sheet', '.mw-sheet', '.social-panel', '.md-menu',
      ],
    },
    /* ── 卡片 ── */
    {
      material: 'regular', lens: true, hover: true,
      selectors: [
        '.md-card', '.md-expansion', '.home-box:not(.borderless)', '.music-track-card', '.item-tile',
        '.game-card', '.social-card', '.info-card', '.share-expansion', '.summary-box', '.legend', '.node-body',
      ],
    },
    /* ── 按钮 ── */
    { material: 'clear', lens: false, tint: 'primary', hover: true, selectors: ['.md-filled-btn'] },
    { material: 'clear', lens: false, tint: 'secondary', hover: true, selectors: ['.md-tonal-btn'] },
    { material: 'clear', lens: false, hover: true, selectors: ['.md-elevated-btn', '.md-outlined-btn'] },
    { material: 'compact', lens: false, hover: true, selectors: ['.md-switch'] },
    /* ── 可点的小件 ── */
    {
      material: 'compact', lens: false, hover: true,
      selectors: [
        '.list-user-card', '.all-card', '.mini-card', '.sheet-body .opt', '.social-tabs button',
        '.site-tabs button', '.frame-rate-options button', '.platform-tab', '.room-tab', '.cj-item',
        '.qnc .icon-box', '.lan-server', '.lan-list-button', '.server-address', '.card-play',
      ],
    },
    /* ── 静态小件：标签 / 输入 / 气泡 ── */
    {
      material: 'compact', lens: false,
      selectors: [
        '.platform-chip', '.duration-chip', '.progress-track', '.locked-badge', '.badge', '.share-icon-box',
        '.summary-bar', '.social-input', '.chat-compose textarea', '.bitrate-number', '.bitrate-control',
        '.message-bubble', '.search-input', '.account-source select', '.default-quality select',
        '.quality-setting select', '.lyrics-color-setting input', '.history-avatar', '.bg-preview',
        '.qr-loading', '.md-text-field', '.md-dropdown', '.vinyl-hole', '.hop-chip', '.server-badge',
        '.tab-badge', '.voice-nickname', '.channel-badges span', '.small-window-title',
      ],
    },
  ];

  const SURFACE_SELECTOR = ['.lg-glass', ...ROLES.flatMap((role) => role.selectors)].join(', ');
  const HOVER_SELECTOR = ROLES.filter((role) => role.hover)
    .flatMap((role) => role.selectors)
    .concat('.lg-glass')
    .join(', ');

  /* ==================== 规则生成 ==================== */
  const L0 = 'html.liquid-glass.liquid-glass :where';
  const L2 = 'html.liquid-glass.liquid-glass.liquid-glass.liquid-glass :where';
  const L3 = 'html.liquid-glass.liquid-glass.liquid-glass.liquid-glass.liquid-glass';
  const RADIUS = 'var(--lg-r, 0px)';
  const BEVEL = 'var(--lg-bevel, 0px)';

  /* 光学叠层：指针高光 → 四条边 → 四个圆角 → 中心乳浊 → 悬停提亮 → 色调（自上而下） */
  const OPTICS = [
    'radial-gradient(var(--lg-spec-r) at var(--lg-x, 50%) var(--lg-y, 50%), rgb(255 255 255 / calc(0.30 * var(--lg-spec) + 0.1 * var(--lg-press))), rgb(255 255 255 / calc(0.07 * var(--lg-spec))) 46%, transparent 72%)',
    'linear-gradient(to bottom, var(--lgo-t))',
    'linear-gradient(to top, var(--lgo-b))',
    'linear-gradient(to right, var(--lgo-l))',
    'linear-gradient(to left, var(--lgo-r))',
    `radial-gradient(circle ${RADIUS} at ${RADIUS} ${RADIUS}, var(--lgo-tl-c))`,
    `radial-gradient(circle ${RADIUS} at calc(100% - ${RADIUS}) ${RADIUS}, var(--lgo-tr-c))`,
    `radial-gradient(circle ${RADIUS} at ${RADIUS} calc(100% - ${RADIUS}), var(--lgo-bl-c))`,
    `radial-gradient(circle ${RADIUS} at calc(100% - ${RADIUS}) calc(100% - ${RADIUS}), var(--lgo-br-c))`,
    'var(--lgo-body)',
    'linear-gradient(rgb(255 255 255 / calc(0.07 * var(--lg-hover))), rgb(255 255 255 / calc(0.07 * var(--lg-hover))))',
    'var(--lg-tint)',
  ];
  const OPTICS_SIZE = [
    '100% 100%',
    `calc(100% - 2 * ${BEVEL}) ${BEVEL}`,
    `calc(100% - 2 * ${BEVEL}) ${BEVEL}`,
    `${BEVEL} calc(100% - 2 * ${BEVEL})`,
    `${BEVEL} calc(100% - 2 * ${BEVEL})`,
    `${RADIUS} ${RADIUS}`,
    `${RADIUS} ${RADIUS}`,
    `${RADIUS} ${RADIUS}`,
    `${RADIUS} ${RADIUS}`,
    '100% 100%',
    '100% 100%',
    '100% 100%',
  ];
  const OPTICS_POSITION = [
    '0 0',
    `${BEVEL} 0`,
    `${BEVEL} 100%`,
    `0 ${BEVEL}`,
    `100% ${BEVEL}`,
    '0 0',
    '100% 0',
    '0 100%',
    '100% 100%',
    '0 0',
    '0 0',
    '0 0',
  ];
  const OPTICS_LAYERS = [
    'background-image: var(--lg-optics);',
    'background-size: var(--lg-optics-size);',
    'background-position: var(--lg-optics-position);',
    'background-repeat: no-repeat;',
  ].join(' ');
  const LENS_FALLBACK = 'blur(var(--lg-blur)) saturate(var(--lg-saturate))';

  /** 把当前材质的停靠点映射到通用变量名（--lgo-t / --lgo-t-c / …） */
  function materialMapping(material) {
    return (
      EDGE_KEYS.map(
        (edge) =>
          `--lgo-${edge}: var(--lgo-${material}-${edge}); --lgo-${edge}-c: var(--lgo-${material}-${edge}-c);`
      ).join(' ') + ` --lgo-body: var(--lgo-${material}-body);`
    );
  }

  function roleDeclarations(role) {
    const material = GLASS_MATERIALS[role.material] || GLASS_MATERIALS.regular;
    const excluded = role.exclude || '';
    const off = [];
    if (excluded.includes('l')) off.push('--lgo-l: var(--lgo-none);', '--lgo-tl-c: var(--lgo-none-c);', '--lgo-bl-c: var(--lgo-none-c);');
    if (excluded.includes('r')) off.push('--lgo-r: var(--lgo-none);', '--lgo-tr-c: var(--lgo-none-c);', '--lgo-br-c: var(--lgo-none-c);');
    if (excluded.includes('t')) off.push('--lgo-t: var(--lgo-none);', '--lgo-tl-c: var(--lgo-none-c);', '--lgo-tr-c: var(--lgo-none-c);');
    if (excluded.includes('b')) off.push('--lgo-b: var(--lgo-none);', '--lgo-bl-c: var(--lgo-none-c);', '--lgo-br-c: var(--lgo-none-c);');
    return [
      `--lg-material: ${role.material};`,
      `--lg-exclude: ${excluded || 'none'};`,
      `--lg-lens-on: ${role.lens ? 1 : 0};`,
      `--lg-blur: ${material.blur}px;`,
      `--lg-saturate: ${SATURATION[role.material]};`,
      `--lg-shadow: var(--lgsh-${role.material});`,
      `--lg-tint: ${role.tint && role.tint !== 'none' ? `var(--lgt-${role.tint})` : 'none'};`,
      materialMapping(role.material),
      ...off,
    ].join(' ');
  }

  /* 状态：选中 / 激活 / 禁用 —— 同一块玻璃换色调，而不是换一种材质 */
  const STATES = [
    ['.md-fab:disabled, .md-filled-btn:disabled, .md-tonal-btn:disabled, .md-elevated-btn:disabled, .md-outlined-btn:disabled', '--lg-tint: none; --lg-line: color-mix(in srgb, var(--md-on-surface) 10%, transparent); --lg-shadow: none; opacity: 0.6;'],
    ['.sheet-body .opt.selected', '--lg-tint: var(--lgt-primaryBold); color: var(--md-on-primary);'],
    ['.message.local .message-bubble', '--lg-tint: var(--lgt-primaryBold);'],
    ['.frame-rate-options button.selected', '--lg-tint: var(--lgt-primaryBold);'],
    ['.social-tabs button.selected, .site-tabs button.selected', '--lg-tint: var(--lgt-secondary);'],
    ['.platform-tab.selected', '--lg-tint: var(--lgt-secondarySoft);'],
    ['.room-tab.active', '--lg-tint: var(--lgt-primarySoft);'],
    ['.qnc .icon-box.on', '--lg-tint: var(--lgt-primarySoft);'],
    ['.share-expansion.open', '--lg-tint: linear-gradient(rgb(255 255 255 / 0.06), rgb(255 255 255 / 0.06));'],
    ['.home-box:not(.borderless).hovered', '--lg-line: var(--md-primary);'],
    ['.md-switch.on', '--lg-on: 1;'],
    ['.md-switch.dragging', '--lg-press: 1;'],
    ['.md-segmented:has(.segment:active) .segment-pill', '--lg-press: 1;'],
    ['.bottom-nav:has(.bottom-nav-item:active) .selection-pill', '--lg-press: 1;'],
    ['.nav-items.lg-dragging > .selection-indicator, .md-segmented.lg-dragging .segment-pill, .bottom-nav.lg-dragging .selection-pill', '--lg-press: 1;'],
  ];

  /* 组件微调：定位、过渡、装饰件 —— 照搬 v6 已验证的行为 */
  const OVERRIDES = [
    /* 选中块 / 胶囊 / 开关珠 / 悬浮按钮：玻璃模式下脱离文档流 */
    ['.md-switch .thumb, .nav-items > .selection-indicator, .md-segmented .segment-pill, .bottom-nav .selection-pill, .servers-fab, .logs-fab, .mw-fab, .music-fab', 'position: absolute;'],
    ['.md-menu', 'position: fixed;'],
    ['.nav-items, .md-segmented, .bottom-nav', 'position: relative;'],
    /* 胶囊位置由 rAF 弹簧直控：transform 不参与过渡 */
    ['.md-segmented .segment-pill', 'transition-property: --lg-spec, --lg-press, --lg-on, border-color, box-shadow;'],
    ['.bottom-nav .selection-pill', 'transition-property: --lg-spec, --lg-press, --lg-on, border-color, box-shadow;'],
    /* 侧栏选中块：缓慢的形态呼吸 */
    ['.nav-items > .selection-indicator', 'transition: none; animation: lg-morph 9s ease-in-out infinite;'],
    ['.nav-items > .selection-indicator.dragging', 'animation: none;'],
    /* 选项按压的局部渗色 */
    ['.nav-items:not(.lg-dragging) .nav-item:active', 'background: color-mix(in srgb, var(--md-primary) 10%, transparent); border-radius: 12px;'],
    ['.md-segmented:not(.lg-dragging) .segment:active', 'background: color-mix(in srgb, var(--md-primary) 10%, transparent); border-radius: 999px;'],
    ['.bottom-nav .bottom-nav-item:active', 'background: color-mix(in srgb, var(--md-primary) 10%, transparent); border-radius: 999px;'],
    ['.md-segmented.lg-dragging .segment.hovered', 'background: color-mix(in srgb, var(--md-primary) 10%, transparent); border-radius: 999px;'],
    ['.md-segmented.lg-dragging', 'cursor: grabbing;'],
    /* 页面外壳保持透明：环境光 / 自定义背景直达内容层 */
    ['.user-page, .user-page .scroll, .topology-view', 'background: transparent;'],
    /* 浮动标签不绘制矩形衬底 */
    ['.md-text-field.float-label .tf-label.floated, .md-dropdown .dd-label.dd-label, .rf-label', 'background: transparent;'],
    ['.switch-row', 'background: transparent;'],
    ['.edge-label', 'background: color-mix(in srgb, var(--md-surface) 45%, transparent);'],
    /* 黑胶唱片 */
    ['.vinyl-cover', 'background: radial-gradient(circle at 50% 50%, rgb(0 0 0 / 0.16) 0 34%, transparent 35%), conic-gradient(from 210deg, color-mix(in srgb, var(--md-surface-container-high) 72%, transparent), color-mix(in srgb, var(--md-surface-container) 44%, transparent) 27%, color-mix(in srgb, var(--md-surface-container-high) 66%, transparent) 58%, color-mix(in srgb, var(--md-surface-container) 40%, transparent)); box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.22), 0 0 0 2px rgb(255 255 255 / 0.08), 0 10px 34px rgb(0 0 0 / 0.22);'],
    /* 下拉菜单的选中行：玻璃面板内的一层色块 */
    ['.md-menu-item.selected', 'background: color-mix(in srgb, var(--md-primary) 24%, transparent) !important; color: var(--md-on-surface) !important; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--md-primary) 30%, transparent);'],
    /* 开关：主色玻璃管（轨道的边缘光学由统一材质提供）+ 玻璃珠 */
    ['.md-switch', '--lg-tint: linear-gradient(168deg, color-mix(in srgb, var(--md-primary) calc(74% * var(--lg-on)), rgb(150 158 172 / 0.52)), color-mix(in srgb, var(--md-primary) calc(91% * var(--lg-on)), rgb(105 115 133 / 0.36)) 46%, color-mix(in srgb, var(--md-primary) calc(80% * var(--lg-on)), rgb(132 140 155 / 0.48))); border-color: color-mix(in srgb, var(--md-primary) calc(44% * var(--lg-on)), color-mix(in srgb, var(--md-on-surface) 16%, transparent)); box-shadow: 0 1px 2px rgb(0 0 0 / 0.16), 0 3px 10px rgb(0 0 0 / 0.13), 0 2px 16px color-mix(in srgb, var(--md-primary) calc(36% * var(--lg-on)), transparent);'],
    ['.md-switch.dragging .thumb', 'transition: none;'],
    ['.md-switch:not(.dragging) .thumb', 'transition: left 0.38s cubic-bezier(0.22, 1.2, 0.36, 1), width 0.38s cubic-bezier(0.22, 1.2, 0.36, 1), height 0.38s cubic-bezier(0.22, 1.2, 0.36, 1), filter 0.2s ease;'],
    ['.md-switch:disabled', 'opacity: 0.55;'],
    ['.md-switch .thumb', "position: absolute; background-image: none; background-color: transparent; border: none; box-shadow: none; filter: drop-shadow(0 2px 6px rgb(0 0 0 / 0.45)) drop-shadow(0 0.5px 1.5px rgb(0 0 0 / 0.28)) drop-shadow(0 0 9px color-mix(in srgb, var(--md-primary) calc(46% * var(--lg-on)), transparent));"],
    ['.md-switch .thumb::before, .md-switch .thumb::after', "content: ''; position: absolute; inset: 0; border-radius: inherit; pointer-events: none;"],
    ['.md-switch .thumb::before', 'background: linear-gradient(to top, color-mix(in srgb, var(--md-primary) calc(55% * var(--lg-on)), rgb(125 135 155 / 0.45)), transparent 58%), radial-gradient(circle at 50% 40%, rgb(255 255 255 / 0.94), rgb(210 218 232 / 0.52) 66%, rgb(128 140 163 / 0.55)); box-shadow: inset 0 0 0 1px rgb(62 74 94 / calc(0.24 + 0.2 * (1 - var(--lg-on)))), inset 0 -1.5px 2px rgb(255 255 255 / 0.65), inset 0 1px 1.5px rgb(0 0 0 / 0.1);'],
    ['.md-switch .thumb::after', 'background: radial-gradient(4px 4px at 33% 26%, rgb(255 255 255 / 0.95), rgb(255 255 255 / 0.28) 62%, transparent 100%), linear-gradient(to bottom, rgb(255 255 255 / 0.65), transparent 44%), linear-gradient(to top, rgb(255 255 255 / 0.48), transparent 32%), radial-gradient(var(--lg-spec-r) at var(--lg-x, 50%) var(--lg-y, 36%), rgb(255 255 255 / calc(0.45 * var(--lg-spec))), transparent 66%), radial-gradient(calc(var(--lg-spec-r) + 40px) at var(--lg-x, 50%) var(--lg-y, 36%), rgb(255 214 130 / calc(0.22 * var(--lg-press))), transparent 70%);'],
    ['.md-switch:not(:disabled):hover.on .thumb, .md-switch:not(:disabled):hover:not(.on) .thumb, .md-switch:disabled .thumb, .md-switch.on:disabled .thumb', 'background: transparent;'],
  ];

  const AURORA = {
    /* 亮色：主题色直接以三成多的浓度晕开 —— 用容器色（tone 90）会淡到看不出玻璃 */
    light: [
      'radial-gradient(54% 48% at 8% 2%, color-mix(in srgb, var(--md-primary) 38%, transparent), transparent 100%)',
      'radial-gradient(46% 42% at 96% 10%, color-mix(in srgb, var(--md-tertiary) 30%, transparent), transparent 100%)',
      'radial-gradient(58% 52% at 80% 102%, color-mix(in srgb, var(--md-secondary) 26%, transparent), transparent 100%)',
      'radial-gradient(48% 44% at 10% 96%, color-mix(in srgb, var(--md-primary-container) 88%, transparent), transparent 100%)',
    ],
    dark: [
      'radial-gradient(54% 46% at 8% 2%, color-mix(in srgb, var(--md-primary) 46%, transparent), transparent 100%)',
      'radial-gradient(48% 44% at 96% 10%, color-mix(in srgb, var(--md-tertiary) 38%, transparent), transparent 100%)',
      'radial-gradient(56% 50% at 80% 102%, color-mix(in srgb, var(--md-secondary) 32%, transparent), transparent 100%)',
      'radial-gradient(50% 46% at 10% 96%, color-mix(in srgb, var(--md-primary-container) 32%, transparent), transparent 100%)',
    ],
  };

  /** 生成整套规则（主题变量 → 基座 → 角色 → 叠层承载 → 状态 → 组件微调 → 页面底板） */
  export function buildRules() {
    const rules = [];
    const push = (selector, declarations) => rules.push(`${selector} { ${declarations} }`);
    const tints = (set) => Object.entries(set).map(([name, value]) => `--lgt-${name}: ${value};`).join(' ');

    /* 0) 可过渡的状态量：注册之后悬停 / 按压 / 高光才有渐变，而不是硬切 */
    for (const name of ['--lg-spec', '--lg-press', '--lg-hover', '--lg-on']) {
      rules.push(`@property ${name} { syntax: '<number>'; inherits: true; initial-value: 0; }`);
    }

    /* 1) 主题级变量：色调、描边、投影（不含逐元素变量的才能挂在 html 上继承） */
    push('html.liquid-glass', [
      tints(TINTS.light),
      '--lgo-none: linear-gradient(rgba(0 0 0 / 0), rgba(0 0 0 / 0));',
      '--lgo-none-c: rgba(0 0 0 / 0) 0%, rgba(0 0 0 / 0) 100%;',
      '--lgl: rgb(255 255 255 / 0.6);',
      '--lgsh-clear: 0 6px 24px rgb(0 0 0 / 0.07);',
      '--lgsh-regular: 0 1px 2px rgb(0 0 0 / 0.05), 0 12px 32px rgb(0 0 0 / 0.1);',
      '--lgsh-prominent: 0 18px 52px rgb(0 0 0 / 0.22);',
      '--lgsh-compact: 0 1px 2px rgb(0 0 0 / 0.08);',
    ].join(' '));
    push("html.liquid-glass[data-theme-mode='dark']", [
      tints(TINTS.dark),
      '--lgl: rgb(255 255 255 / 0.16);',
      '--lgsh-clear: 0 6px 24px rgb(0 0 0 / 0.3);',
      '--lgsh-regular: 0 1px 2px rgb(0 0 0 / 0.24), 0 12px 32px rgb(0 0 0 / 0.34);',
      '--lgsh-prominent: 0 18px 52px rgb(0 0 0 / 0.56);',
      '--lgsh-compact: 0 1px 2px rgb(0 0 0 / 0.3);',
    ].join(' '));

    /** 材质间接层：--lgo-<材质>-<边> 指向给定模式的那套停靠点 */
    const materialRedirect = (mode) =>
      MATERIAL_KEYS.map((material) =>
        EDGE_KEYS.map(
          (edge) =>
            `--lgo-${material}-${edge}: var(--lgo-${mode}-${material}-${edge}); --lgo-${material}-${edge}-c: var(--lgo-${mode}-${material}-${edge}-c);`
        ).join(' ') + ` --lgo-${material}-body: var(--lgo-${mode}-${material}-body);`
      ).join(' ');

    /* 2) 基座：所有玻璃表面共用的材质声明。光学停靠点必须声明在这里（玻璃元素自己
     *    匹配的规则）而不是 html 上 —— 列表里的 var(--lg-bevel) / var(--lg-r) 是逐元素
     *    量出来的，自定义属性中的 var() 在声明所在元素上就地替换，挂到 html 上就会
     *    因为那里没有这两个变量而整条失效。 */
    push(`${L0}(${SURFACE_SELECTOR})`, [
      buildGlassVariables('light'),
      materialRedirect('light'),
      '--lg-material: regular;',
      '--lg-exclude: none;',
      '--lg-lens-on: 1;',
      '--lg-tint: none;',
      '--lg-blur: 11px;',
      '--lg-saturate: 1.35;',
      '--lg-spec-r: 120px;',
      '--lg-line: var(--lgl);',
      '--lg-shadow: var(--lgsh-regular);',
      `--lg-lens: var(--lg-lens-base, ${LENS_FALLBACK});`,
      materialMapping('regular'),
      `--lg-optics: ${OPTICS.join(', ')};`,
      `--lg-optics-size: ${OPTICS_SIZE.join(', ')};`,
      `--lg-optics-position: ${OPTICS_POSITION.join(', ')};`,
      'isolation: isolate;',
      'background-color: transparent !important;',
      'border-color: var(--lg-line);',
      'box-shadow: var(--lg-shadow);',
      '-webkit-backdrop-filter: var(--lg-lens);',
      'backdrop-filter: var(--lg-lens);',
    ].join(' '));
    /* 暗色：同一批表面换成暗环境的那套停靠点（选择器多一个属性，优先级高于基座） */
    push(`html.liquid-glass.liquid-glass[data-theme-mode='dark'] :where(${SURFACE_SELECTOR})`, [
      buildGlassVariables('dark'),
      materialRedirect('dark'),
    ].join(' '));

    /* 3) 角色 */
    for (const role of ROLES) push(`html.liquid-glass.liquid-glass.liquid-glass :where(${role.selectors.join(', ')})`, roleDeclarations(role));

    /* 4) 叠层承载：伪元素（或元素本体兜底） */
    push(`${L0}([data-lg-pos='rel'])`, 'position: relative;');
    push(`${L0}([data-lg-mode='after'])::after, ${L0}([data-lg-mode='before'])::before`, [
      "content: '' !important;",
      'position: absolute;',
      'inset: 0;',
      'z-index: -1;',
      'border-radius: inherit;',
      'pointer-events: none;',
      OPTICS_LAYERS,
      'transition: --lg-spec 320ms cubic-bezier(0.2, 0, 0, 1), --lg-hover 220ms ease, --lg-press 160ms ease, --lg-on 300ms cubic-bezier(0.2, 0, 0, 1);',
    ].join(' '));
    push(`${L0}([data-lg-mode='self'])`, `background-image: var(--lg-optics) !important; background-size: var(--lg-optics-size) !important; background-position: var(--lg-optics-position) !important; background-repeat: no-repeat !important;`);

    /* 5) 状态 */
    for (const [selector, declarations] of STATES) push(`${L2}(${selector})`, declarations);
    rules.push(`@media (hover: hover) { ${L2}(${HOVER_SELECTOR}):hover:not(:disabled) { --lg-hover: 1; --lg-spec: 1; } }`);
    push(`${L2}(${HOVER_SELECTOR}):active:not(:disabled)`, '--lg-press: 1;');
    /* 按压 / 拖动时切到更清透、色散更强的透镜（热滤镜在首次按压时才生成） */
    const hot = `--lg-lens: var(--lg-lens-hot, var(--lg-lens-base, ${LENS_FALLBACK}));`;
    push(`${L2}([data-lg-key]):active`, hot);
    push(`${L2}(.nav-items.lg-dragging [data-lg-key]), ${L2}(.md-segmented.lg-dragging [data-lg-key]), ${L2}(.bottom-nav.lg-dragging [data-lg-key])`, hot);
    /* 按钮按压回弹 */
    push(`${L2}(.md-fab:active:not(:disabled)), ${L2}(.md-filled-btn:active:not(:disabled)), ${L2}(.md-tonal-btn:active:not(:disabled)), ${L2}(.md-elevated-btn:active:not(:disabled)), ${L2}(.md-outlined-btn:active:not(:disabled)), ${L2}(.sheet-body .opt.selected:active)`, 'transform: scale(0.97);');

    /* 6) 组件微调 */
    for (const [selector, declarations] of OVERRIDES) push(`${L3} :where(${selector})`, declarations);
    rules.push('@keyframes lg-morph { 0%, 100% { border-radius: 16px 14px 15px 14px; } 33% { border-radius: 14px 16px 14px 15px; } 66% { border-radius: 15px 14px 16px 14px; } }');

    /* 7) 页面底板：环境光。玻璃后面若是一块纯色，再好的光学也看不出来 ——
     *    未设置自定义背景时，由主题色在 body 上铺一层缓慢过渡的极光；
     *    子页整体做一层磨砂页保证可读，卡片再叠在它上面。 */
    const aurora = (mode) =>
      `background-color: var(--md-surface); background-image: ${AURORA[mode].join(', ')}; background-attachment: fixed; background-size: cover; background-position: center; background-repeat: no-repeat;`;
    push(`${L3}:not(.has-custom-bg) body`, aurora('light'));
    push(`${L3}[data-theme-mode='dark']:not(.has-custom-bg) body`, aurora('dark'));
    push(`${L3} .main-screen, ${L3} .main-screen .home-page, ${L3} .route-overlay`, 'background: transparent;');
    /* 自定义背景 + 玻璃：把 50% 的可读性遮罩降到 26%，让玻璃有东西可折射 */
    push(`${L3}.has-custom-bg .main-screen`, 'background-image: linear-gradient(color-mix(in srgb, var(--md-surface) 26%, transparent), color-mix(in srgb, var(--md-surface) 26%, transparent)), var(--astral-bg-image);');
    push(`${L3} .sub-page`, 'background: color-mix(in srgb, var(--md-surface) 64%, transparent); -webkit-backdrop-filter: blur(28px) saturate(1.25); backdrop-filter: blur(28px) saturate(1.25);');
    push(`${L3} .lyrics-page`, 'background: color-mix(in srgb, var(--md-surface) 42%, transparent); -webkit-backdrop-filter: blur(32px) saturate(1.2); backdrop-filter: blur(32px) saturate(1.2);');

    /* 8) 减少动态效果 */
    rules.push(`@media (prefers-reduced-motion: reduce) { ${L0}([data-lg-mode])::after, ${L0}([data-lg-mode])::before { transition: none; } ${L3} .nav-items > .selection-indicator { animation: none; } }`);
    return rules.join('\n');
  }

  /* ==================== 透镜引擎 ==================== */
  const DISPERSION = dispersionScales();
  const RANGE = Object.fromEntries(
    MATERIAL_KEYS.map((key) => [key, maxDisplacement(GLASS_MATERIALS[key]) || 1])
  );
  /** 本引擎写进元素 style 的全部属性（卸载时逐个移除，不碰组件自己的内联样式） */
  const MY_PROPERTIES = [
    '--lg-r', '--lg-bevel', '--lg-blur', '--lg-saturate', '--lg-lens-base', '--lg-lens-hot',
    '--lgo-body', ...EDGE_KEYS.flatMap((edge) => [`--lgo-${edge}`, `--lgo-${edge}-c}`]),
  ];
  /** 位移贴图的最长边 / 最短边像素数：够描出 1px 级的高光线，又不至于逐像素太贵 */
  const MAP_LONG = 320;
  const MAP_SHORT = 32;
  /** 触发折射透镜的屏幕条件：移动端与低内存设备只保留 CSS 磨砂 */
  const LENS_ENABLED =
    typeof window !== 'undefined' &&
    !isAndroid() &&
    !(navigator.deviceMemory && navigator.deviceMemory < 4) &&
    !window.matchMedia('(prefers-reduced-transparency: reduce)').matches;

  const engine = {
    on: false,
    svg: null,
    style: null,
    seq: 0,
    scanTimer: 0,
    lensTimer: 0,
    frame: 0,
    building: false,
    /** key → { url, node, map, hotUrl, hotNode, job, elements } */
    filters: new Map(),
    /** 待生成的尺寸组：key → { …job, elements } */
    groups: new Map(),
    waiting: new Map(),
    targets: new Set(),
    stamps: new Set(),
    ro: null,
    mo: null,
    handlers: [],
  };

  const pseudoTaken = (element, pseudo) => {
    const content = getComputedStyle(element, pseudo).content;
    return content !== 'none' && content !== 'normal';
  };

  /**
   * 给一个玻璃元素量体裁衣：圆角、滚边宽度、材质降级、叠层挂载位置、透镜。
   * 任何一项都不改变布局：只写自定义属性与 data-* 标记。
   */
  function stamp(element) {
    if (!engine.on) return;
    const rect = element.getBoundingClientRect();
    if (rect.width < 6 || rect.height < 6) return;
    const style = getComputedStyle(element);
    if (style.display === 'contents') return;

    const radiusText = style.borderTopLeftRadius.trim();
    let radius = parseFloat(radiusText) || 0;
    if (radiusText.endsWith('%')) radius = (radius * Math.min(rect.width, rect.height)) / 100;
    radius = Math.min(radius, rect.width / 2, rect.height / 2);

    const materialKey = style.getPropertyValue('--lg-material').trim();
    const nominalKey = GLASS_MATERIALS[materialKey] ? materialKey : 'regular';
    const nominal = GLASS_MATERIALS[nominalKey];
    const shortest = Math.min(rect.width, rect.height);
    /* 小件放不下完整滚边：整体换成窄边带材质，轮廓仍然完整 */
    const appliedKey = shortest < nominal.bevel * 2.4 ? 'compact' : nominalKey;
    const material = GLASS_MATERIALS[appliedKey];
    /* 滚边不能超过圆角，也不能吃掉整条短边 */
    const bevel = Math.max(1.5, Math.min(material.bevel, radius * 0.92, shortest * 0.45));
    const excludedText = style.getPropertyValue('--lg-exclude').trim();
    const excluded = excludedText === 'none' ? '' : excludedText;

    if (!element.dataset.lgMode) {
      /* input / select / textarea 等空元素没有伪元素：叠层直接画在元素本体上 */
      const tag = element.tagName;
      const voidLike = /^(INPUT|SELECT|TEXTAREA|IMG|HR)$/.test(tag);
      const after = !voidLike && pseudoTaken(element, '::after');
      const before = !voidLike && pseudoTaken(element, '::before');
      element.dataset.lgMode = voidLike || (after && before) ? 'self' : after ? 'before' : 'after';
    }
    if (style.position === 'static') element.dataset.lgPos = 'rel';

    const inline = element.style;
    inline.setProperty('--lg-r', `${radius.toFixed(1)}px`);
    inline.setProperty('--lg-bevel', `${bevel.toFixed(2)}px`);
    /* 材质降级只能写在行内：角色规则里的 --lgo-* 是按名义材质映射的。
     * 角色规则关掉的边（屏幕边界）这里保持关闭，不能被行内映射重新打开。 */
    if ((element.dataset.lgSet || '') !== appliedKey) {
      element.dataset.lgSet = appliedKey;
      inline.setProperty('--lg-blur', `${material.blur}px`);
      inline.setProperty('--lg-saturate', `${SATURATION[appliedKey]}`);
      inline.setProperty('--lgo-body', `var(--lgo-${appliedKey}-body)`);
      for (const edge of EDGE_KEYS) {
        const side = edge[0];
        if (excluded.includes(side)) continue;
        inline.setProperty(`--lgo-${edge}`, `var(--lgo-${appliedKey}-${edge})`);
        inline.setProperty(`--lgo-${edge}-c`, `var(--lgo-${appliedKey}-${edge}-c)`);
      }
    }

    if (style.getPropertyValue('--lg-lens-on').trim() === '1' && LENS_ENABLED) {
      const key = `${appliedKey}|${excluded}|${Math.round(rect.width)}x${Math.round(rect.height)}|${Math.round(radius)}`;
      if (element.dataset.lgKey !== key) element.dataset.lgKey = key;
      engine.waiting.set(element, {
        key,
        materialKey: appliedKey,
        w: Math.round(rect.width),
        h: Math.round(rect.height),
        r: Math.round(radius),
        excluded,
      });
      clearTimeout(engine.lensTimer);
      engine.lensTimer = setTimeout(flushLens, 180);
    } else if (element.dataset.lgKey) {
      delete element.dataset.lgKey;
      inline.removeProperty('--lg-lens-base');
      inline.removeProperty('--lg-lens-hot');
    }
  }

  function queueStamp(element) {
    engine.stamps.add(element);
    if (engine.frame) return;
    engine.frame = requestAnimationFrame(() => {
      engine.frame = 0;
      for (const element of engine.stamps) stamp(element);
      engine.stamps.clear();
    });
  }

  function scan() {
    engine.scanTimer = 0;
    if (!engine.on) return;
    const seen = new Set();
    for (const element of document.querySelectorAll(SURFACE_SELECTOR)) {
      seen.add(element);
      if (!engine.targets.has(element)) {
        engine.targets.add(element);
        engine.ro.observe(element);
        stamp(element);
      } else if (!element.style.getPropertyValue('--lg-r')) {
        /* 组件重写了 style 属性，把量好的尺寸冲掉了：重新量 */
        stamp(element);
      }
    }
    for (const element of engine.targets) {
      if (!seen.has(element)) {
        engine.ro.unobserve(element);
        engine.targets.delete(element);
      }
    }
  }

  function scheduleScan() {
    if (!engine.on || engine.scanTimer) return;
    engine.scanTimer = setTimeout(scan, 140);
  }

  function flushLens() {
    engine.lensTimer = 0;
    for (const [element, job] of engine.waiting) {
      const entry = engine.filters.get(job.key);
      if (entry) {
        entry.elements.add(element);
        element.style.setProperty('--lg-lens-base', entry.url);
        if (entry.hotUrl) element.style.setProperty('--lg-lens-hot', entry.hotUrl);
      } else {
        const group = engine.groups.get(job.key);
        if (group) group.elements.push(element);
        else engine.groups.set(job.key, { ...job, elements: [element] });
      }
    }
    engine.waiting.clear();
    pump();
  }

  /** 逐个尺寸组生成透镜；位移贴图按行分片，每片控制在约 7000 像素，不占满一帧 */
  function pump() {
    if (engine.building) return;
    const next = engine.groups.entries().next();
    if (next.done) return;
    const [key, job] = next.value;
    engine.groups.delete(key);
    engine.building = true;

    let ratio = Math.min(1, MAP_LONG / Math.max(job.w, job.h));
    if (Math.min(job.w, job.h) * ratio < MAP_SHORT) ratio = MAP_SHORT / Math.min(job.w, job.h);
    const mapW = Math.max(16, Math.round(job.w * ratio));
    const mapH = Math.max(16, Math.round(job.h * ratio));
    const canvas = document.createElement('canvas');
    canvas.width = mapW;
    canvas.height = mapH;
    const context = canvas.getContext('2d');
    if (!context) {
      engine.building = false;
      return;
    }
    const image = context.createImageData(mapW, mapH);
    const material = GLASS_MATERIALS[job.materialKey];
    const range = RANGE[job.materialKey];
    const rowsPerTick = Math.max(4, Math.floor(7000 / mapW));
    let row = 0;
    const tick = () => {
      if (!engine.on) {
        engine.building = false;
        return;
      }
      const until = Math.min(mapH, row + rowsPerTick);
      for (; row < until; row++) {
        lensRow(image.data, row, mapW, mapH, job.w, job.h, job.r, material, range, job.excluded);
      }
      if (row < mapH) {
        setTimeout(tick, 0);
        return;
      }
      context.putImageData(image, 0, 0);
      const map = canvas.toDataURL();
      const entry = { url: '', node: null, map, hotUrl: '', hotNode: null, job, elements: new Set() };
      const margin = Math.ceil(range * DISPERSION.b * 1.15 + material.blur * 3 + 2);
      entry.url = appendFilter(
        lensFilter({
          id: `lg7-${engine.seq++}`,
          w: job.w,
          h: job.h,
          blur: material.blur,
          mapHref: map,
          range,
          scales: DISPERSION,
          margin,
          saturation: SATURATION[job.materialKey],
        }),
        entry
      );
      engine.filters.set(key, entry);
      for (const element of job.elements) {
        entry.elements.add(element);
        element.style.setProperty('--lg-lens-base', entry.url);
      }
      trimFilters();
      engine.building = false;
      pump();
    };
    tick();
  }

  function appendFilter(markup, entry, hot = false) {
    const parsed = new DOMParser().parseFromString(
      `<svg xmlns="http://www.w3.org/2000/svg">${markup}</svg>`,
      'image/svg+xml'
    ).documentElement.firstElementChild;
    engine.svg.querySelector('defs').append(parsed);
    if (hot) entry.hotNode = parsed;
    else entry.node = parsed;
    return `url("#${parsed.id}")`;
  }

  /** 热滤镜：同一张位移贴图，几乎不磨砂、色散更强 —— 按下去像捏了一下玻璃 */
  function ensureHot(element) {
    const key = element.dataset.lgKey;
    if (!key || element.style.getPropertyValue('--lg-lens-hot')) return;
    const entry = engine.filters.get(key);
    if (!entry || entry.hotNode) return;
    const { job } = entry;
    const material = GLASS_MATERIALS[job.materialKey];
    const range = RANGE[job.materialKey];
    const stretch = 1.9;
    entry.hotUrl = appendFilter(
      lensFilter({
        id: `lg7h-${engine.seq++}`,
        w: job.w,
        h: job.h,
        blur: Math.min(0.8, material.blur * 0.25),
        mapHref: entry.map,
        range,
        scales: {
          r: 1 + (DISPERSION.r - 1) * stretch,
          g: 1,
          b: 1 + (DISPERSION.b - 1) * stretch,
        },
        margin: Math.ceil(range * DISPERSION.b * 1.15 * stretch + material.blur * 3 + 2),
        saturation: Math.min(1.8, SATURATION[job.materialKey] + 0.15),
      }),
      entry,
      true
    );
    for (const target of entry.elements) target.style.setProperty('--lg-lens-hot', entry.hotUrl);
  }

  /** 滤镜缓存上限：超出后淘汰最早的一批，引用它们的元素退回 CSS 磨砂 */
  function trimFilters() {
    if (engine.filters.size <= 40) return;
    for (const [key, entry] of engine.filters) {
      if (engine.filters.size <= 24) break;
      entry.node?.remove();
      entry.hotNode?.remove();
      for (const element of entry.elements) {
        element.style.removeProperty('--lg-lens-base');
        element.style.removeProperty('--lg-lens-hot');
      }
      engine.filters.delete(key);
    }
  }

  /* ==================== 挂载 / 卸载 ==================== */

  /** 开启液态玻璃：注入规则、扫描表面、挂观察器与指针跟随。返回卸载函数。 */
  export function mountGlass(svg) {
    if (!svg || engine.on) return () => {};
    engine.on = true;
    engine.svg = svg;
    if (!engine.style) {
      engine.style = document.createElement('style');
      engine.style.id = 'lg-rules';
      engine.style.textContent = buildRules();
    }
    document.head.append(engine.style);

    engine.ro = new ResizeObserver((entries) => {
      for (const entry of entries) queueStamp(entry.target);
    });
    engine.mo = new MutationObserver(scheduleScan);
    engine.mo.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['style'] });

    const listen = (target, type, handler, options) => {
      target.addEventListener(type, handler, options);
      engine.handlers.push(() => target.removeEventListener(type, handler, options));
    };
    listen(document, 'pointermove', (event) => {
      const element = event.target?.closest?.('.lg-spec, .lg-glass, .md-switch, .md-card, .md-fab, .md-filled-btn, .md-tonal-btn, .home-box');
      if (!element) return;
      const rect = element.getBoundingClientRect();
      element.style.setProperty('--lg-x', `${event.clientX - rect.left}px`);
      element.style.setProperty('--lg-y', `${event.clientY - rect.top}px`);
    }, { passive: true });
    listen(document, 'pointerdown', (event) => {
      const element = event.target?.closest?.('[data-lg-key]');
      if (element) ensureHot(element);
    }, { capture: true, passive: true });
    listen(document, 'scroll', scheduleScan, true);
    listen(window, 'resize', scheduleScan);

    scan();
    return unmountGlass;
  }

  export function unmountGlass() {
    if (!engine.on) return;
    engine.on = false;
    clearTimeout(engine.scanTimer);
    clearTimeout(engine.lensTimer);
    cancelAnimationFrame(engine.frame);
    engine.scanTimer = 0;
    engine.frame = 0;
    engine.ro?.disconnect();
    engine.mo?.disconnect();
    for (const detach of engine.handlers) detach();
    engine.handlers = [];
    engine.style?.remove();
    for (const element of engine.targets) {
      for (const property of MY_PROPERTIES) element.style.removeProperty(property);
      delete element.dataset.lgMode;
      delete element.dataset.lgPos;
      delete element.dataset.lgSet;
      delete element.dataset.lgKey;
    }
    engine.targets.clear();
    engine.waiting.clear();
    engine.groups.clear();
    engine.stamps.clear();
    engine.filters.clear();
    engine.svg?.querySelector('defs')?.replaceChildren();
  }

  /* 调试 / 截图工具入口 */
  if (typeof window !== 'undefined') {
    window.lg5 = { mountGlass, unmountGlass, scan, stamp, buildRules };
  }
</script>

<script>
  import { sm } from '../../services/ServiceManager.svelte';

  let defsSvg;

  $effect(() => {
    const forced = new URLSearchParams(location.search).get('glass') === '1';
    const on = Boolean(sm.appSettingsState.liquidGlass || forced);
    document.documentElement.classList.toggle('liquid-glass', on);
    if (!on) return;
    return mountGlass(defsSvg);
  });
</script>

<!-- 仅承载按元素尺寸生成的透镜滤镜 -->
<svg class="lg-defs" aria-hidden="true" focusable="false" bind:this={defsSvg}>
  <defs></defs>
</svg>

<style>
  .lg-defs {
    position: absolute;
    width: 0;
    height: 0;
    pointer-events: none;
  }
</style>
