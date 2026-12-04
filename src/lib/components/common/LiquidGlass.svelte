<script>
  /** 液态玻璃 v6 —— 真实物理玻璃：圆角矩形 SDF → quarter-fillet 倒角剖面 →
   * 逐像素法线 → 凸透镜折射位移贴图（三通道色散）+ Blinn-Phong 双光源光照贴图 +
   * 厚度吸收贴图。折射通过 backdrop-filter: url(#filter) 实现（Chromium 已验证
   * 会采样元素框外像素），中心仅磨砂、几乎全透；光照/吸收以带 alpha 的贴图
   * 直接叠在折射背景上。由 sm.appSettingsState.liquidGlass 开关整体启停。 */
  import { sm } from '../../services/ServiceManager.svelte';

  const SVG_NS = 'http://www.w3.org/2000/svg';
  const GLASS_SELECTOR = '.lg-glass, .md-card, .home-box:not(.borderless), .md-fab, .md-filled-btn, .md-tonal-btn, .md-elevated-btn, .md-outlined-btn, .md-menu, .md-dialog, .list-user-card, .all-card, .mini-card';

  /* ==================== 物理玻璃引擎 ==================== */
  const MAP_CAP = 320;          // 贴图分辨率上限（不计性能预算）
  const SURFACE = 22;           // 高度→法线斜率增益
  const SLOPE_MAX = 4.2;        // 法线最大倾斜（避免边缘数值爆炸）
  const cache = new Map();
  let defsSvg = null;
  let seq = 0;

  const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
  const smoothstep = (a, b, t) => {
    const x = clamp((t - a) / (b - a), 0, 1);
    return x * x * (3 - 2 * x);
  };
  const norm = (v) => {
    const l = Math.hypot(v[0], v[1], v[2]) || 1;
    return [v[0] / l, v[1] / l, v[2] / l];
  };

  function sdf(x, y, w, h, r) {
    const rr = Math.min(r, w / 2, h / 2);
    const qx = Math.abs(x - w / 2) - (w / 2 - rr);
    const qy = Math.abs(y - h / 2) - (h / 2 - rr);
    return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - rr;
  }

  /** ∇sdf（指向外），单位 px/px（0.5px 中心差分） */
  function grad(x, y, w, h, r) {
    const e = 0.5;
    return [
      (sdf(x + e, y, w, h, r) - sdf(x - e, y, w, h, r)) / (2 * e),
      (sdf(x, y + e, w, h, r) - sdf(x, y - e, w, h, r)) / (2 * e),
    ];
  }

  /** 圆角倒角高度剖面斜率：边缘竖直切线（quarter-fillet），向内迅速变平 */
  function slopeAt(d, band) {
    if (d <= 0 || d >= band) return 0;
    const u = 1 - d / band;
    const den = Math.sqrt(Math.max(0.0025, 1 - u * u));
    return clamp(u / den / band, 0, SLOPE_MAX);
  }

  function mapSize(w, h) {
    const ratio = Math.min(1, MAP_CAP / Math.max(w, h));
    return [Math.max(12, Math.round(w * ratio)), Math.max(12, Math.round(h * ratio))];
  }

  function makeCanvas(mw, mh) {
    const c = document.createElement('canvas');
    c.width = mw;
    c.height = mh;
    return c;
  }

  /* ---------- 1) 折射位移贴图：RG = 归一化位移，A = 边缘带权重 ---------- */
  function buildLensMap(w, h, r, band, maxOff) {
    const [mw, mh] = mapSize(w, h);
    const canvas = makeCanvas(mw, mh);
    const ctx = canvas.getContext('2d');
    const img = ctx.createImageData(mw, mh);
    const data = img.data;
    for (let j = 0; j < mh; j++) {
      for (let i = 0; i < mw; i++) {
        const x = ((i + 0.5) * w) / mw;
        const y = ((j + 0.5) * h) / mh;
        const d = -sdf(x, y, w, h, r);
        const idx = (j * mw + i) * 4;
        data[idx + 2] = 128;
        if (d < -0.75) { data[idx] = 128; data[idx + 1] = 128; data[idx + 3] = 0; continue; }
        const [gx, gy] = grad(x, y, w, h, r);
        const gl = Math.hypot(gx, gy) || 1;
        const t = clamp(d / band, 0, 1);
        // 凸透镜：越靠边缘采样越深（1-t)^2.15，把内侧画面放大折到边缘
        const f = Math.pow(1 - t, 2.15);
        const ox = -(gx / gl) * f * maxOff;
        const oy = -(gy / gl) * f * maxOff;
        data[idx] = Math.round(clamp(128 + (ox / maxOff) * 127, 0, 255));
        data[idx + 1] = Math.round(clamp(128 + (oy / maxOff) * 127, 0, 255));
        data[idx + 3] = Math.round(255 * (1 - smoothstep(0.18, 0.95, t)));
      }
    }
    ctx.putImageData(img, 0, 0);
    return canvas.toDataURL();
  }

  /* ---------- 2) 光照贴图：Blinn-Phong 双光源 + 菲涅尔 + 棱镜色散环 ---------- */
  function hslToRgb(h, s, l) {
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const hp = h / 60;
    const x = c * (1 - Math.abs((hp % 2) - 1));
    let r = 0, g = 0, b = 0;
    if (hp < 1) { r = c; g = x; }
    else if (hp < 2) { r = x; g = c; }
    else if (hp < 3) { g = c; b = x; }
    else if (hp < 4) { g = x; b = c; }
    else if (hp < 5) { r = x; b = c; }
    else { r = c; b = x; }
    const m = l - c / 2;
    return [(r + m) * 255, (g + m) * 255, (b + m) * 255];
  }

  function buildLightMap(w, h, r, band) {
    const [mw, mh] = mapSize(w, h);
    const canvas = makeCanvas(mw, mh);
    const ctx = canvas.getContext('2d');
    const img = ctx.createImageData(mw, mh);
    const data = img.data;
    const L = norm([-0.44, -0.70, 0.56]);
    const H1 = norm([L[0], L[1], L[2] + 1]);
    const L2 = norm([0.52, 0.66, 0.62]);
    const H2 = norm([L2[0], L2[1], L2[2] + 1]);
    for (let j = 0; j < mh; j++) {
      for (let i = 0; i < mw; i++) {
        const x = ((i + 0.5) * w) / mw;
        const y = ((j + 0.5) * h) / mh;
        const d = -sdf(x, y, w, h, r);
        const idx = (j * mw + i) * 4;
        const t = clamp(d / band, 0, 1);
        if (t >= 0.999) { data[idx + 3] = 0; continue; }
        const [gx, gy] = grad(x, y, w, h, r);
        const gl = Math.hypot(gx, gy) || 1;
        const s = slopeAt(d, band) * SURFACE;
        const nx = -(gx / gl) * s;
        const ny = -(gy / gl) * s;
        const N = norm([nx, ny, 1]);
        const ndh = Math.max(0, N[0] * H1[0] + N[1] * H1[1] + N[2] * H1[2]);
        const ndh2 = Math.max(0, N[0] * H2[0] + N[1] * H2[1] + N[2] * H2[2]);
        const spec = Math.pow(ndh, 96) * 2.3;      // 锐利镜面
        const gloss = Math.pow(ndh, 14) * 0.17;    // 柔光泽
        const fres = Math.pow(1 - clamp(N[2], 0, 1), 3.1) * 0.52; // 菲涅尔边缘
        const fill = Math.pow(ndh2, 26) * 0.3;     // 底部补光
        const prism = Math.pow(1 - t, 6.5) * 0.2;  // 棱镜色散环（色相沿轮廓旋转）
        const ang = Math.atan2(-gy, -gx);
        const hue = (((ang / Math.PI) * 180 + 360) % 360 + 300) % 360;
        const pr = hslToRgb(hue, 0.9, 0.6);
        const a = clamp(spec + gloss + fres + fill + prism, 0, 1);
        const mix = a > 0 ? clamp(prism / a, 0, 1) : 0;
        data[idx] = Math.round(255 * (1 - mix) + pr[0] * mix);
        data[idx + 1] = Math.round(250 * (1 - mix) + pr[1] * mix);
        data[idx + 2] = Math.round(243 * (1 - mix) + pr[2] * mix);
        data[idx + 3] = Math.round(a * 255);
      }
    }
    ctx.putImageData(img, 0, 0);
    return canvas.toDataURL();
  }

  /* ---------- 3) 厚度吸收贴图：背光侧加深 + 接触暗线 ---------- */
  function buildShadeMap(w, h, r, band) {
    const [mw, mh] = mapSize(w, h);
    const canvas = makeCanvas(mw, mh);
    const ctx = canvas.getContext('2d');
    const img = ctx.createImageData(mw, mh);
    const data = img.data;
    const Lxy = norm([-0.44, -0.70, 0]).slice(0, 2);
    for (let j = 0; j < mh; j++) {
      for (let i = 0; i < mw; i++) {
        const x = ((i + 0.5) * w) / mw;
        const y = ((j + 0.5) * h) / mh;
        const d = -sdf(x, y, w, h, r);
        const idx = (j * mw + i) * 4;
        const t = clamp(d / band, 0, 1);
        if (t >= 0.999) { data[idx + 3] = 0; continue; }
        const [gx, gy] = grad(x, y, w, h, r);
        const gl = Math.hypot(gx, gy) || 1;
        const nx = gx / gl;
        const ny = gy / gl;
        const away = clamp(-(nx * Lxy[0] + ny * Lxy[1]), 0, 1);
        const depth = Math.pow(1 - t, 2.6);
        const absorb = depth * (0.09 + 0.52 * away);
        const contact = 0.26 * Math.exp(-t * 42);
        const a = clamp(absorb + contact, 0, 0.82);
        data[idx] = 6;
        data[idx + 1] = 8;
        data[idx + 2] = 14;
        data[idx + 3] = Math.round(a * 255);
      }
    }
    ctx.putImageData(img, 0, 0);
    return canvas.toDataURL();
  }

  /* ---------- 4) SVG 滤镜：磨砂 + 三通道色散折射 → 边缘折射带 ---------- */
  function el(name, attrs, kids) {
    const node = document.createElementNS(SVG_NS, name);
    for (const k in attrs) node.setAttribute(k, String(attrs[k]));
    if (kids) node.append(...kids);
    return node;
  }

  function buildFilter(id, w, h, r, band, blur, disp) {
    const maxOff = band * 1.15;
    const mapUrl = buildLensMap(w, h, r, band, maxOff);
    const m = band * 1.5 + blur * 3 + 2;
    const f = el('filter', {
      id,
      filterUnits: 'userSpaceOnUse',
      x: -m,
      y: -m,
      width: w + m * 2,
      height: h + m * 2,
      'color-interpolation-filters': 'sRGB',
    });
    f.append(
      el('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: blur, result: 'frost' }),
      el('feImage', {
        href: mapUrl, x: 0, y: 0, width: w, height: h,
        preserveAspectRatio: 'none', result: 'map',
      }),
    );
    const scale = 2 * maxOff;
    const ch = (input, values, result) =>
      el('feColorMatrix', { in: input, type: 'matrix', values, result });
    if (disp > 0.001) {
      // 液体边缘色散：R/G/B 三通道按 (1-d, 1, 1+d) 不同位移折射后相加
      f.append(
        el('feDisplacementMap', {
          in: 'SourceGraphic', in2: 'map', scale: scale * (1 - disp),
          xChannelSelector: 'R', yChannelSelector: 'G', result: 'dR',
        }),
        el('feDisplacementMap', {
          in: 'SourceGraphic', in2: 'map', scale,
          xChannelSelector: 'R', yChannelSelector: 'G', result: 'dG',
        }),
        el('feDisplacementMap', {
          in: 'SourceGraphic', in2: 'map', scale: scale * (1 + disp),
          xChannelSelector: 'R', yChannelSelector: 'G', result: 'dB',
        }),
        ch('dR', '1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0', 'cR'),
        ch('dG', '0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0', 'cG'),
        ch('dB', '0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0', 'cB'),
        el('feComposite', {
          in: 'cR', in2: 'cG', operator: 'arithmetic',
          k1: 0, k2: 1, k3: 1, k4: 0, result: 'cRG',
        }),
        el('feComposite', {
          in: 'cRG', in2: 'cB', operator: 'arithmetic',
          k1: 0, k2: 1, k3: 1, k4: 0, result: 'lens',
        }),
      );
    } else {
      f.append(
        el('feDisplacementMap', {
          in: 'SourceGraphic', in2: 'map', scale,
          xChannelSelector: 'R', yChannelSelector: 'G', result: 'lens',
        }),
      );
    }
    f.append(
      el('feComposite', { in: 'lens', in2: 'map', operator: 'in', result: 'rim' }),
      el('feMerge', {}, [
        el('feMergeNode', { in: 'frost' }),
        el('feMergeNode', { in: 'rim' }),
      ]),
    );
    defsSvg?.querySelector('defs')?.appendChild(f);
    return `url(#${id})`;
  }

  function assetsFor(w, h, r, band, blur, disp) {
    const qw = Math.max(10, Math.round(w / 8) * 8);
    const qh = Math.max(10, Math.round(h / 8) * 8);
    const qr = Math.max(0, Math.round(r / 4) * 4);
    const key = `${qw}x${qh}r${qr}b${band}s${blur}d${disp}`;
    if (!cache.has(key)) {
      if (cache.size > 300) {
        defsSvg?.querySelectorAll('filter').forEach((n) => n.remove());
        cache.clear();
      }
      cache.set(key, {
        lens: buildFilter(`lg6-${seq++}`, qw, qh, qr, band, blur, disp),
        hot: buildFilter(`lg6-${seq++}`, qw, qh, qr, band, Math.min(blur, 2), disp * 1.8),
        light: `url("${buildLightMap(qw, qh, qr, band)}")`,
        shade: `url("${buildShadeMap(qw, qh, qr, band)}")`,
      });
    }
    return cache.get(key);
  }

  const num = (target, prop, fallback, lo, hi) => {
    const v = parseFloat(getComputedStyle(target).getPropertyValue(prop));
    return clamp(Number.isFinite(v) ? v : fallback, lo, hi);
  };

  function apply(target) {
    if (!defsSvg || !target.isConnected) return;
    const rect = target.getBoundingClientRect();
    if (rect.width < 6 || rect.height < 6) return;
    const style = getComputedStyle(target);
    const radius = Math.min(
      parseFloat(style.borderTopLeftRadius) || 12,
      Math.min(rect.width, rect.height) / 2,
    );
    const band = num(target, '--lg-band', 18, 2, 64);
    const blur = num(target, '--lg-blur', 4, 0, 60);
    const disp = num(target, '--lg-disp', 0.12, 0, 0.4);
    const assets = assetsFor(rect.width, rect.height, radius, band, blur, disp);
    const s = target.style;
    if (s.getPropertyValue('--lg-lens-base') !== assets.lens) s.setProperty('--lg-lens-base', assets.lens);
    if (s.getPropertyValue('--lg-lens-hot') !== assets.hot) s.setProperty('--lg-lens-hot', assets.hot);
    if (s.getPropertyValue('--lg-light') !== assets.light) s.setProperty('--lg-light', assets.light);
    if (s.getPropertyValue('--lg-shade') !== assets.shade) s.setProperty('--lg-shade', assets.shade);
  }

  function scan(root) {
    if (!defsSvg) return;
    for (const n of (root || document).querySelectorAll(GLASS_SELECTOR)) apply(n);
  }

  /* 供开发/试验页面手动调用（lg5.init + lg5.scan） */
  window.lg5 = { init: (svgEl) => { defsSvg = svgEl; scan(); }, scan, apply };

  /* ==================== 生命周期 ==================== */
  $effect(() => {
    const on = sm.appSettingsState.liquidGlass;
    document.documentElement.classList.toggle('liquid-glass', on);
    if (!on) return;
    let scanTimer = 0;
    const runScan = () => {
      clearTimeout(scanTimer);
      scanTimer = 0;
      const seen = new Set();
      for (const element of document.querySelectorAll(GLASS_SELECTOR)) {
        seen.add(element);
        if (!applied.has(element)) resizeObserver.observe(element);
        apply(element);
      }
      for (const element of applied) {
        if (!seen.has(element)) {
          resizeObserver.unobserve(element);
          applied.delete(element);
        }
      }
    };
    const schedule = () => {
      if (!scanTimer) scanTimer = setTimeout(runScan, 120);
    };
    const resizeObserver = new ResizeObserver((entries) => {
      for (const entry of entries) apply(entry.target);
    });
    const applied = new Set();
    const mutations = new MutationObserver(schedule);
    mutations.observe(document.body, { childList: true, subtree: true });
    const move = (event) => {
      const element = event.target?.closest?.('.lg-spec, .md-card, .md-fab, .md-btn');
      if (!element) return;
      const rect = element.getBoundingClientRect();
      element.style.setProperty('--lg-x', `${event.clientX - rect.left}px`);
      element.style.setProperty('--lg-y', `${event.clientY - rect.top}px`);
    };
    document.addEventListener('pointermove', move, { passive: true });
    document.addEventListener('scroll', schedule, true);
    window.addEventListener('resize', schedule);
    runScan();
    return () => {
      clearTimeout(scanTimer);
      mutations.disconnect();
      resizeObserver.disconnect();
      document.removeEventListener('pointermove', move);
      document.removeEventListener('scroll', schedule, true);
      window.removeEventListener('resize', schedule);
      document.documentElement.classList.remove('liquid-glass');
      for (const element of applied) {
        element.style.removeProperty('--lg-lens-base');
        element.style.removeProperty('--lg-lens-hot');
        element.style.removeProperty('--lg-light');
        element.style.removeProperty('--lg-shade');
      }
      applied.clear();
      defsSvg?.querySelectorAll('filter').forEach((node) => node.remove());
      cache.clear();
    };
  });
</script>

<!-- 仅承载按组件尺寸生成的物理玻璃滤镜 -->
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

  /* ===== 液态玻璃 v6 全局光学材质 =====
   * 每个玻璃元素 = backdrop-filter: url(#物理滤镜)（磨砂 + 边缘三通道色散折射，
   * backdrop 会采样元素框外画面）+ 元素自身 background 叠三层带 alpha 贴图：
   *   指针镜面高光(screen) → 光照贴图(Blinn-Phong+菲涅尔+棱镜环) →
   *   厚度吸收贴图(背光加深+接触暗线) → 组件色调
   * 中心不铺任何白膜/实色：卡片中心全透，只留磨砂与边缘光学。 */
  :global {
@property --lg-spec {
  syntax: '<number>';
  inherits: true;
  initial-value: 0;
}
@property --lg-press {
  syntax: '<number>';
  inherits: true;
  initial-value: 0;
}
@property --lg-on {
  syntax: '<number>';
  inherits: true;
  initial-value: 0;
}

/* ---- 玻璃材质基座 ---- */
html.liquid-glass .lg-glass,
html.liquid-glass .md-card,
html.liquid-glass .home-box:not(.borderless),
html.liquid-glass .md-fab,
html.liquid-glass .md-filled-btn,
html.liquid-glass .md-tonal-btn,
html.liquid-glass .md-elevated-btn,
html.liquid-glass .md-outlined-btn,
html.liquid-glass .md-menu,
html.liquid-glass .md-dialog,
html.liquid-glass .list-user-card,
html.liquid-glass .all-card,
html.liquid-glass .mini-card {
  --lg-band: 18px;   /* 边缘折射带宽度（各组件覆盖） */
  --lg-blur: 9px;    /* 中心磨砂半径 */
  --lg-disp: 0.12;   /* 三通道色散强度 */
  --lg-spec-r: 110px;
  --lg-tint: transparent;
  --lg-lens: var(--lg-lens-base, none);
  position: relative;
  isolation: isolate;
  background-color: transparent;
  background-image:
    radial-gradient(
      var(--lg-spec-r) at var(--lg-x, 50%) var(--lg-y, 50%),
      rgb(255 255 255 / calc(0.34 * var(--lg-spec))),
      rgb(255 255 255 / calc(0.07 * var(--lg-spec))) 45%,
      transparent 72%
    ),
    var(--lg-light, none),
    var(--lg-shade, none),
    var(--lg-tint);
  background-size: auto, 100% 100%, 100% 100%, auto;
  background-repeat: no-repeat;
  background-position: 0 0;
  border: 1px solid color-mix(in srgb, var(--md-on-surface) 15%, transparent);
  box-shadow:
    inset 0 0 0 1px rgb(255 255 255 / calc(0.4 + 0.3 * var(--lg-press))),
    inset 0 0 0.5px 0.5px rgb(0 0 0 / 0.1),
    inset 0 3px 2px rgb(255 255 255 / 0.86),
    inset 0 -3px 2px rgb(255 255 255 / 0.62),
    inset 2px 0 2px rgb(255 255 255 / 0.34),
    inset -2px 0 2px rgb(255 255 255 / 0.34),
    0 1px 2px rgba(0, 0, 0, 0.12),
    0 4px 14px rgba(0, 0, 0, 0.12);
  -webkit-backdrop-filter: var(--lg-lens);
  backdrop-filter: var(--lg-lens);
  transition:
    --lg-spec 320ms cubic-bezier(0.2, 0, 0, 1),
    --lg-press 180ms ease,
    --lg-on 300ms cubic-bezier(0.2, 0, 0, 1),
    border-color 240ms ease,
    box-shadow 240ms ease,
    transform 150ms ease;
}

/* ---- 按住：切强色散滤镜（液态流动） ---- */
html.liquid-glass .lg-glass:active,
html.liquid-glass .lg-glass.lg-pressed,
html.liquid-glass .lg-dragging .lg-glass,
html.liquid-glass .md-card:active:not(:has(:active)),
html.liquid-glass .home-box:not(.borderless):active:not(:has(:active)),
html.liquid-glass .md-fab:active,
html.liquid-glass .md-filled-btn:active,
html.liquid-glass .md-tonal-btn:active,
html.liquid-glass .md-elevated-btn:active,
html.liquid-glass .md-outlined-btn:active {
  --lg-lens: var(--lg-lens-hot, var(--lg-lens-base, none));
  --lg-press: 1;
}

/* ---- 悬停：镜面高光亮起 + 投影加深 ---- */
html.liquid-glass .lg-glass:hover,
html.liquid-glass .lg-glass.lg-hover,
html.liquid-glass .md-card:hover,
html.liquid-glass .list-user-card:hover,
html.liquid-glass .all-card:hover,
html.liquid-glass .mini-card:hover,
html.liquid-glass .home-box:not(.borderless):hover,
html.liquid-glass .md-fab:hover,
html.liquid-glass .md-filled-btn:hover,
html.liquid-glass .md-tonal-btn:hover,
html.liquid-glass .md-elevated-btn:hover,
html.liquid-glass .md-outlined-btn:hover {
  --lg-spec: 1;
  box-shadow:
    0 1px 2px rgba(0, 0, 0, 0.14),
    0 6px 20px rgba(0, 0, 0, 0.16);
}

/* ---- 按压回弹 ---- */
html.liquid-glass .md-fab:active,
html.liquid-glass .md-filled-btn:active,
html.liquid-glass .md-tonal-btn:active,
html.liquid-glass .md-elevated-btn:active,
html.liquid-glass .md-outlined-btn:active {
  transform: scale(0.97);
}

/* ---- 选项按压的局部渗色 ---- */
html.liquid-glass .nav-items:not(.lg-dragging) .nav-item:active,
html.liquid-glass .md-segmented:not(.lg-dragging) .segment:active,
html.liquid-glass .bottom-nav .bottom-nav-item:active {
  background: color-mix(in srgb, var(--md-primary) 10%, transparent);
  border-radius: 999px;
}
html.liquid-glass .nav-items:not(.lg-dragging) .nav-item:active {
  border-radius: 12px;
}
html.liquid-glass .md-segmented.lg-dragging .segment.hovered {
  background: color-mix(in srgb, var(--md-primary) 10%, transparent);
  border-radius: 999px;
}
html.liquid-glass .md-segmented.lg-dragging {
  cursor: grabbing;
}

/* ---- 按钮中心透明（压过组件实色底） ---- */
html.liquid-glass body .md-fab,
html.liquid-glass body .md-filled-btn,
html.liquid-glass body .md-tonal-btn,
html.liquid-glass body .md-elevated-btn,
html.liquid-glass body .md-outlined-btn {
  background-color: transparent;
}

/* ---- 绝对定位的玻璃元素 ---- */
html.liquid-glass .md-switch .thumb,
html.liquid-glass .nav-items > .selection-indicator,
html.liquid-glass .md-segmented .segment-pill,
html.liquid-glass .bottom-nav .selection-pill,
html.liquid-glass .servers-fab,
html.liquid-glass .logs-fab,
html.liquid-glass .mw-fab,
html.liquid-glass .music-fab {
  position: absolute;
}

/* ---- 弹出菜单保持 fixed ---- */
html.liquid-glass .md-menu {
  position: fixed;
}

/* ============================================================
 * 卡片：全透玻璃板
 * ============================================================ */
html.liquid-glass .user-page {
  background: transparent;
}
html.liquid-glass .user-page .scroll {
  background: transparent;
}

html.liquid-glass .md-card,
html.liquid-glass .home-box:not(.borderless) {
  --lg-band: 16px;
  --lg-blur: 4px;
  --lg-spec-r: 150px;
}
html.liquid-glass .settings-card > .md-card {
  border-radius: 16px;
  --lg-band: 17px;
  --lg-blur: 4px;
}
html.liquid-glass .home-box:not(.borderless).hovered {
  border-color: var(--md-primary);
}

/* ============================================================
 * 悬浮面板：菜单 / 对话框（近实色 tint 保证任意内容上可读）
 * ============================================================ */
html.liquid-glass .md-menu,
html.liquid-glass .md-dialog {
  --lg-band: 20px;
  --lg-blur: 16px;
  --lg-spec-r: 160px;
  --lg-tint:
    linear-gradient(
      160deg,
      color-mix(in srgb, var(--md-surface-container) 88%, rgb(255 255 255 / 0.4)),
      color-mix(in srgb, var(--md-surface-container) 92%, rgb(255 255 255 / 0.2)) 55%,
      color-mix(in srgb, var(--md-surface-container) 90%, rgb(255 255 255 / 0.3))
    );
}

/* ============================================================
 * 按钮：彩色玻璃（色调由 --lg-tint 承载）
 * ============================================================ */
html.liquid-glass .md-fab {
  --lg-band: 14px;
  --lg-blur: 9px;
  --lg-spec-r: 90px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary-container) 30%, rgb(255 255 255 / 0.34)),
      color-mix(in srgb, var(--md-primary-container) 44%, rgb(255 255 255 / 0.08)) 58%,
      color-mix(in srgb, var(--md-primary-container) 26%, rgb(255 255 255 / 0.2))
    );
}
html.liquid-glass .md-filled-btn {
  --lg-band: 10px;
  --lg-blur: 7px;
  --lg-spec-r: 70px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 36%, rgb(255 255 255 / 0.3)),
      color-mix(in srgb, var(--md-primary) 50%, rgb(255 255 255 / 0.06)) 58%,
      color-mix(in srgb, var(--md-primary) 28%, rgb(255 255 255 / 0.18))
    );
}
html.liquid-glass .md-tonal-btn {
  --lg-band: 10px;
  --lg-blur: 7px;
  --lg-spec-r: 70px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-secondary-container) 32%, rgb(255 255 255 / 0.32)),
      color-mix(in srgb, var(--md-secondary-container) 46%, rgb(255 255 255 / 0.08)) 58%,
      color-mix(in srgb, var(--md-secondary-container) 26%, rgb(255 255 255 / 0.2))
    );
}
html.liquid-glass .md-elevated-btn,
html.liquid-glass .md-outlined-btn {
  --lg-band: 10px;
  --lg-blur: 7px;
  --lg-spec-r: 70px;
  --lg-tint:
    linear-gradient(
      155deg,
      rgb(255 255 255 / 0.14),
      rgb(255 255 255 / 0.02) 45%,
      rgb(0 0 0 / 0.01)
    );
}
html.liquid-glass .md-filled-btn:disabled,
html.liquid-glass .md-tonal-btn:disabled,
html.liquid-glass .md-elevated-btn:disabled,
html.liquid-glass .md-outlined-btn:disabled,
html.liquid-glass .md-fab:disabled {
  --lg-tint:
    linear-gradient(
      155deg,
      rgb(255 255 255 / 0.12),
      transparent 60%
    );
  border-color: color-mix(in srgb, var(--md-on-surface) 10%, transparent);
  box-shadow: none;
}
html.liquid-glass .md-fab.connect-fab {
  transition:
    width 200ms cubic-bezier(0, 0, 0.2, 1),
    --lg-spec 320ms cubic-bezier(0.2, 0, 0, 1),
    --lg-press 180ms ease,
    --lg-on 300ms cubic-bezier(0.2, 0, 0, 1),
    border-color 240ms ease,
    box-shadow 240ms ease,
    transform 150ms ease;
}

/* ============================================================
 * 开关：主色玻璃管 + 玻璃珠 thumb
 * ============================================================ */
html.liquid-glass .md-switch {
  --lg-band: 7px;
  --lg-blur: 6px;
  --lg-spec-r: 70px;
  --lg-tint:
    linear-gradient(
      168deg,
      color-mix(in srgb, var(--md-primary) calc(74% * var(--lg-on)), rgb(150 158 172 / 0.52)),
      color-mix(in srgb, var(--md-primary) calc(91% * var(--lg-on)), rgb(105 115 133 / 0.36)) 46%,
      color-mix(in srgb, var(--md-primary) calc(80% * var(--lg-on)), rgb(132 140 155 / 0.48))
    );
  border-color: color-mix(
    in srgb,
    var(--md-primary) calc(44% * var(--lg-on)),
    color-mix(in srgb, var(--md-on-surface) 16%, transparent)
  );
  box-shadow:
    inset 0 0 0 1px rgb(255 255 255 / calc(0.4 + 0.3 * var(--lg-on) + 0.2 * var(--lg-press))),
    inset 0 0 0.5px 0.5px rgb(0 0 0 / calc(0.14 + 0.1 * (1 - var(--lg-on)))),
    inset 0 2px 1.5px rgb(255 255 255 / 0.98),
    inset 0 -2.5px 2px rgb(255 255 255 / 0.6),
    0 1px 2px rgb(0 0 0 / 0.16),
    0 3px 10px rgb(0 0 0 / 0.13),
    0 2px 16px color-mix(in srgb, var(--md-primary) calc(36% * var(--lg-on)), transparent);
}
html.liquid-glass .md-switch.on {
  --lg-on: 1;
}
html.liquid-glass .md-switch.dragging {
  --lg-press: 1;
}
html.liquid-glass .md-switch.dragging .thumb {
  transition: none;
}
html.liquid-glass .md-switch:not(.dragging) .thumb {
  transition:
    left 0.38s cubic-bezier(0.22, 1.2, 0.36, 1),
    width 0.38s cubic-bezier(0.22, 1.2, 0.36, 1),
    height 0.38s cubic-bezier(0.22, 1.2, 0.36, 1),
    filter 0.2s ease;
}
html.liquid-glass .md-switch:disabled {
  opacity: 0.55;
}
/* thumb：玻璃珠（双层全幅铺满，不做边缘带） */
html.liquid-glass .md-switch .thumb {
  --lg-band: 5px;
  --lg-blur: 2px;
  --lg-spec-r: 42px;
  position: absolute;
  background-image: none;
  background-color: transparent;
  border: none;
  box-shadow: none;
  filter:
    drop-shadow(0 2px 6px rgb(0 0 0 / 0.45))
    drop-shadow(0 0.5px 1.5px rgb(0 0 0 / 0.28))
    drop-shadow(0 0 9px color-mix(in srgb, var(--md-primary) calc(46% * var(--lg-on)), transparent));
}
html.liquid-glass .md-switch .thumb::before,
html.liquid-glass .md-switch .thumb::after {
  content: '';
  position: absolute;
  inset: 0;
  border-radius: inherit;
  pointer-events: none;
}
/* 珠底：致密玻璃核 + 底部折射管色 */
html.liquid-glass .md-switch .thumb::before {
  background:
    linear-gradient(
      to top,
      color-mix(in srgb, var(--md-primary) calc(55% * var(--lg-on)), rgb(125 135 155 / 0.45)),
      transparent 58%
    ),
    radial-gradient(
      circle at 50% 40%,
      rgb(255 255 255 / 0.94),
      rgb(210 218 232 / 0.52) 66%,
      rgb(128 140 163 / 0.55)
    );
  box-shadow:
    inset 0 0 0 1px rgb(62 74 94 / calc(0.24 + 0.2 * (1 - var(--lg-on)))),
    inset 0 -1.5px 2px rgb(255 255 255 / 0.65),
    inset 0 1px 1.5px rgb(0 0 0 / 0.1);
}
/* 珠面：镜面热点 + 上部受光 + 底缘反光 + 指针跟随高光 */
html.liquid-glass .md-switch .thumb::after {
  background:
    radial-gradient(
      4px 4px at 33% 26%,
      rgb(255 255 255 / 0.95),
      rgb(255 255 255 / 0.28) 62%,
      transparent 100%
    ),
    linear-gradient(to bottom, rgb(255 255 255 / 0.65), transparent 44%),
    linear-gradient(to top, rgb(255 255 255 / 0.48), transparent 32%),
    radial-gradient(
      var(--lg-spec-r) at var(--lg-x, 50%) var(--lg-y, 36%),
      rgb(255 255 255 / calc(0.45 * var(--lg-spec))),
      transparent 66%
    ),
    radial-gradient(
      calc(var(--lg-spec-r) + 40px) at var(--lg-x, 50%) var(--lg-y, 36%),
      rgb(255 214 130 / calc(0.22 * var(--lg-press))),
      transparent 70%
    );
}
html.liquid-glass .md-switch:not(:disabled):hover.on .thumb,
html.liquid-glass .md-switch:not(:disabled):hover:not(.on) .thumb,
html.liquid-glass .md-switch:disabled .thumb,
html.liquid-glass .md-switch.on:disabled .thumb {
  background: transparent;
}

/* ============================================================
 * 侧边栏选中框 / 分段控件胶囊 / 底部导航胶囊
 * ============================================================ */
html.liquid-glass .nav-items {
  position: relative;
}
html.liquid-glass .nav-items > .selection-indicator {
  --lg-band: 16px;
  --lg-blur: 9px;
  --lg-spec-r: 90px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 22%, rgb(255 255 255 / 0.42)),
      color-mix(in srgb, var(--md-primary) 32%, rgb(255 255 255 / 0.16)) 52%,
      color-mix(in srgb, var(--md-primary) 18%, rgb(255 255 255 / 0.34))
    );
  background-color: transparent;
  border-color: color-mix(in srgb, var(--md-primary) 30%, transparent);
  box-shadow:
    0 1px 2px rgba(0, 0, 0, 0.14),
    0 5px 16px color-mix(in srgb, var(--md-primary) 32%, transparent),
    0 0 0 1px color-mix(in srgb, var(--md-primary) 18%, transparent);
  transition: none;
  animation: lg-morph 9s ease-in-out infinite;
}
html.liquid-glass .nav-items > .selection-indicator.dragging {
  animation: none;
}
@keyframes lg-morph {
  0%, 100% { border-radius: 16px 14px 15px 14px; }
  33% { border-radius: 14px 16px 14px 15px; }
  66% { border-radius: 15px 14px 16px 14px; }
}

html.liquid-glass .md-segmented {
  position: relative;
}
html.liquid-glass .md-segmented .segment-pill {
  --lg-band: 11px;
  --lg-blur: 7px;
  --lg-spec-r: 80px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 15%, rgb(255 255 255 / 0.44)),
      color-mix(in srgb, var(--md-secondary-container) 56%, rgb(255 255 255 / 0.22)) 55%,
      color-mix(in srgb, var(--md-primary) 9%, rgb(255 255 255 / 0.32))
    );
  /* 胶囊位置由 rAF 弹簧直控：transform 不参与过渡 */
  transition-property: --lg-spec, --lg-press, --lg-on, border-color, box-shadow;
}
html.liquid-glass .md-segmented:has(.segment:active) .segment-pill,
html.liquid-glass .md-segmented.lg-dragging .segment-pill {
  --lg-press: 1;
}

html.liquid-glass .bottom-nav {
  position: relative;
}
html.liquid-glass .bottom-nav .selection-pill {
  --lg-band: 12px;
  --lg-blur: 8px;
  --lg-spec-r: 80px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 13%, rgb(255 255 255 / 0.42)),
      color-mix(in srgb, var(--md-secondary-container) 52%, rgb(255 255 255 / 0.24)) 55%,
      color-mix(in srgb, var(--md-primary) 8%, rgb(255 255 255 / 0.32))
    );
  transition-property: --lg-spec, --lg-press, --lg-on, border-color, box-shadow;
}
html.liquid-glass .bottom-nav:has(.bottom-nav-item:active) .selection-pill,
html.liquid-glass .bottom-nav.lg-dragging .selection-pill {
  --lg-press: 1;
}

/* ============================================================
 * 房间设置弹窗选项按钮
 * ============================================================ */
html.liquid-glass .sheet-body .opt.selected {
  --lg-band: 9px;
  --lg-blur: 6px;
  --lg-spec-r: 64px;
  --lg-tint:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 40%, rgb(255 255 255 / 0.2)),
      color-mix(in srgb, var(--md-primary) 54%, rgb(255 255 255 / 0.05)) 55%,
      color-mix(in srgb, var(--md-primary) 34%, rgb(255 255 255 / 0.16))
    );
  border-color: color-mix(in srgb, var(--md-primary) 55%, rgb(255 255 255 / 0.3));
  box-shadow:
    0 1px 2px rgb(0 0 0 / 0.14),
    0 3px 12px rgb(0 0 0 / 0.16);
  color: var(--md-on-primary);
}
html.liquid-glass .sheet-body .opt.selected:active {
  transform: scale(0.96);
}

/* ---- 减少动态效果偏好 ---- */
@media (prefers-reduced-motion: reduce) {
  html.liquid-glass .lg-glass,
  html.liquid-glass .lg-glass::before,
  html.liquid-glass .lg-glass::after {
    transition: none;
    animation: none;
  }
}

/* ---- 成员卡：小卡窄边带 ---- */
html.liquid-glass .list-user-card,
html.liquid-glass .all-card,
html.liquid-glass .mini-card {
  --lg-band: 10px;
  --lg-blur: 14px;
  --lg-spec-r: 120px;
}

/* 浮动标签不绘制矩形衬底 */
html.liquid-glass .md-text-field.float-label .tf-label.floated,
html.liquid-glass .md-dropdown .dd-label.dd-label,
html.liquid-glass .rf-label {
  background: transparent;
}
html.liquid-glass .switch-row {
  background: transparent;
}
html.liquid-glass .edge-label {
  background: color-mix(in srgb, var(--md-surface) 45%, transparent);
}

/* ---- status bar ---- */
html.liquid-glass .status-bar {
  background: color-mix(in srgb, var(--md-primary-container) 52%, transparent);
  -webkit-backdrop-filter: blur(18px) saturate(1.5);
  backdrop-filter: blur(18px) saturate(1.5);
  box-shadow: inset 0 -1px 0 rgb(255 255 255 / 0.16);
}

/* ---- sub page shell + app bar ---- */
html.liquid-glass .sub-page {
  background: transparent;
}
html.liquid-glass .sub-app-bar {
  background: color-mix(in srgb, var(--md-surface) 56%, transparent);
  -webkit-backdrop-filter: blur(20px) saturate(1.5);
  backdrop-filter: blur(20px) saturate(1.5);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.18),
    0 1px 0 color-mix(in srgb, var(--md-on-surface) 10%, transparent);
}

/* ---- user page / topology / lyrics roots ---- */
html.liquid-glass .topology-view {
  background: transparent;
}
html.liquid-glass .lyrics-page {
  background: color-mix(in srgb, var(--md-surface) 52%, transparent);
  -webkit-backdrop-filter: blur(18px) saturate(1.4);
  backdrop-filter: blur(18px) saturate(1.4);
}

/* ---- vinyl ---- */
html.liquid-glass .vinyl-cover {
  background:
    radial-gradient(circle at 50% 50%, rgb(0 0 0 / 0.16) 0 34%, transparent 35%),
    conic-gradient(
      from 210deg,
      color-mix(in srgb, var(--md-surface-container-high) 72%, transparent),
      color-mix(in srgb, var(--md-surface-container) 44%, transparent) 27%,
      color-mix(in srgb, var(--md-surface-container-high) 66%, transparent) 58%,
      color-mix(in srgb, var(--md-surface-container) 40%, transparent)
    );
  box-shadow:
    inset 0 0 0 1px rgb(255 255 255 / 0.22),
    0 0 0 2px rgb(255 255 255 / 0.08),
    0 10px 34px rgb(0 0 0 / 0.22);
}
html.liquid-glass .vinyl-hole {
  background: color-mix(in srgb, var(--md-surface) 74%, transparent);
  -webkit-backdrop-filter: blur(6px);
  backdrop-filter: blur(6px);
}
html.liquid-glass .quality-setting select {
  background: rgb(255 255 255 / 0.1);
  border-color: color-mix(in srgb, var(--md-on-surface) 20%, transparent);
}

/* ---- library track card ---- */
html.liquid-glass .music-track-card {
  background: rgb(255 255 255 / 0.09);
}
html.liquid-glass .platform-chip,
html.liquid-glass .duration-chip {
  background: rgb(255 255 255 / 0.14);
  -webkit-backdrop-filter: blur(8px) saturate(1.3);
  backdrop-filter: blur(8px) saturate(1.3);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.3);
}

/* ---- quick network config ---- */
html.liquid-glass .qnc .icon-box {
  background: rgb(255 255 255 / 0.1);
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.16);
}
html.liquid-glass .qnc .icon-box.on {
  background:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 30%, rgb(255 255 255 / 0.42)),
      color-mix(in srgb, var(--md-primary) 42%, rgb(255 255 255 / 0.12))
    );
  box-shadow:
    inset 0 0 0 1px color-mix(in srgb, var(--md-primary) 38%, transparent),
    0 2px 10px color-mix(in srgb, var(--md-primary) 24%, transparent);
}

/* ---- canvas jump tiles ---- */
html.liquid-glass .cj-item {
  background: rgb(255 255 255 / 0.12);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.3),
    inset 0 0 0 1px rgb(255 255 255 / 0.14),
    0 2px 8px rgb(0 0 0 / 0.12);
  -webkit-backdrop-filter: blur(12px) saturate(1.35);
  backdrop-filter: blur(12px) saturate(1.35);
}
html.liquid-glass .cj-item.hover {
  background: rgb(255 255 255 / 0.2);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.36),
    inset 0 0 0 1px rgb(255 255 255 / 0.2),
    0 4px 14px rgb(0 0 0 / 0.16);
}
html.liquid-glass .cj-search .md-text-field {
  background: rgb(255 255 255 / 0.12);
}

/* ---- connect progress track + ip lock badge ---- */
html.liquid-glass .progress-track {
  background: rgb(255 255 255 / 0.14);
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.18);
}
html.liquid-glass .locked-badge {
  background: color-mix(in srgb, var(--md-secondary-container) 46%, transparent);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.28);
}

/* ---- magicwall bottom sheet ---- */
html.liquid-glass .mw-sheet {
  background: color-mix(in srgb, var(--md-surface-container-low) 74%, transparent);
  -webkit-backdrop-filter: blur(26px) saturate(1.6);
  backdrop-filter: blur(26px) saturate(1.6);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.34),
    0 12px 40px rgb(0 0 0 / 0.26);
}

/* ---- NAT result badge ---- */
html.liquid-glass .badge {
  background: color-mix(in srgb, var(--md-primary-container) 58%, transparent);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.24);
}

/* ---- room tabs ---- */
html.liquid-glass .room-tab {
  background: rgb(255 255 255 / 0.08);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.16);
}
html.liquid-glass .room-tab.active {
  background:
    linear-gradient(
      155deg,
      color-mix(in srgb, var(--md-primary) 22%, rgb(255 255 255 / 0.34)),
      color-mix(in srgb, var(--md-primary) 32%, rgb(255 255 255 / 0.1))
    );
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.38),
    0 2px 10px color-mix(in srgb, var(--md-primary) 18%, transparent);
}

/* ---- room sheets ---- */
html.liquid-glass .settings-dialog,
html.liquid-glass .reorder-dialog,
html.liquid-glass .share-dialog,
html.liquid-glass .bottom-sheet,
html.liquid-glass .reorder-sheet,
html.liquid-glass .lan-sheet {
  background: color-mix(in srgb, var(--md-surface) 80%, transparent);
  -webkit-backdrop-filter: blur(28px) saturate(1.55);
  backdrop-filter: blur(28px) saturate(1.55);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.34),
    0 14px 44px rgb(0 0 0 / 0.26);
}
html.liquid-glass .item-tile,
html.liquid-glass .game-card {
  background: rgb(255 255 255 / 0.08);
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.12);
  -webkit-backdrop-filter: blur(10px) saturate(1.3);
  backdrop-filter: blur(10px) saturate(1.3);
}

/* ---- room settings option buttons (unselected) ---- */
html.liquid-glass .sheet-body .opt {
  background: rgb(255 255 255 / 0.08);
  border-color: rgb(255 255 255 / 0.16);
}
html.liquid-glass .sheet-body .opt:hover {
  background: rgb(255 255 255 / 0.14);
}

/* ---- share / paste dialogs ---- */
html.liquid-glass .share-icon-box {
  background: color-mix(in srgb, var(--md-primary-container) 46%, transparent);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.3);
}
html.liquid-glass .info-card,
html.liquid-glass .share-expansion,
html.liquid-glass .summary-box {
  background: rgb(255 255 255 / 0.08);
  -webkit-backdrop-filter: blur(10px) saturate(1.3);
  backdrop-filter: blur(10px) saturate(1.3);
}
html.liquid-glass .share-expansion.open {
  background: rgb(255 255 255 / 0.14);
}
html.liquid-glass .summary-bar {
  background: color-mix(in srgb, var(--md-secondary-container) 34%, transparent);
  -webkit-backdrop-filter: blur(12px) saturate(1.35);
  backdrop-filter: blur(12px) saturate(1.35);
}

/* ---- room social panel ---- */
html.liquid-glass .social-panel {
  background: color-mix(in srgb, var(--md-surface) 70%, transparent);
  -webkit-backdrop-filter: blur(26px) saturate(1.5);
  backdrop-filter: blur(26px) saturate(1.5);
  box-shadow:
    inset 0 1px 0 rgb(255 255 255 / 0.24),
    -12px 0 36px rgb(0 0 0 / 0.16);
}
html.liquid-glass .social-card {
  background: rgb(255 255 255 / 0.08);
  border-color: rgb(255 255 255 / 0.16);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.2);
}
html.liquid-glass .social-input,
html.liquid-glass .chat-compose textarea,
html.liquid-glass .bitrate-number {
  background: rgb(255 255 255 / 0.1);
  border-color: rgb(255 255 255 / 0.18);
}
html.liquid-glass .message-bubble {
  background: rgb(255 255 255 / 0.12);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.24);
}
html.liquid-glass .message.local .message-bubble {
  background: color-mix(in srgb, var(--md-primary) 86%, transparent);
}
html.liquid-glass .social-tabs button,
html.liquid-glass .site-tabs button,
html.liquid-glass .frame-rate-options button {
  background: rgb(255 255 255 / 0.08);
}
html.liquid-glass .social-tabs button.selected,
html.liquid-glass .site-tabs button.selected {
  background: color-mix(in srgb, var(--md-secondary-container) 46%, transparent);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.3);
}
html.liquid-glass .social-tabs button:not(.selected):hover,
html.liquid-glass .site-tabs button:not(.selected):hover,
html.liquid-glass .frame-rate-options button:not(.selected):hover {
  background: rgb(255 255 255 / 0.14);
}
html.liquid-glass .frame-rate-options button.selected {
  background: var(--md-primary);
}

/* ---- topology ---- */
html.liquid-glass .legend,
html.liquid-glass .node-body {
  background: rgb(255 255 255 / 0.1);
  -webkit-backdrop-filter: blur(12px) saturate(1.35);
  backdrop-filter: blur(12px) saturate(1.35);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.26);
}

/* ---- settings pages ---- */
html.liquid-glass .platform-tab.selected {
  background: color-mix(in srgb, var(--md-secondary-container) 52%, transparent);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.28);
}
html.liquid-glass .search-input,
html.liquid-glass .account-source select,
html.liquid-glass .default-quality select,
html.liquid-glass .lyrics-color-setting input {
  background: rgb(255 255 255 / 0.1);
  border-color: rgb(255 255 255 / 0.18);
}
html.liquid-glass .qr-loading {
  background: rgb(255 255 255 / 0.08);
}
html.liquid-glass .history-avatar {
  background: color-mix(in srgb, var(--md-primary-container) 52%, transparent);
}
html.liquid-glass .bg-preview {
  background: rgb(255 255 255 / 0.08);
}

/* ---- dropdowns selected row ---- */
html.liquid-glass .md-menu-item.selected {
  background: color-mix(in srgb, var(--md-primary) 24%, transparent) !important;
  color: var(--md-on-surface) !important;
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--md-primary) 30%, transparent);
}

/* ---- dark theme ---- */
html.liquid-glass[data-theme-mode='dark'] .status-bar,
html.liquid-glass[data-theme-mode='dark'] .sub-app-bar {
  background: color-mix(in srgb, var(--md-surface) 62%, transparent);
}
html.liquid-glass[data-theme-mode='dark'] .music-track-card,
html.liquid-glass[data-theme-mode='dark'] .qnc .icon-box,
html.liquid-glass[data-theme-mode='dark'] .cj-item,
html.liquid-glass[data-theme-mode='dark'] .cj-search .md-text-field,
html.liquid-glass[data-theme-mode='dark'] .room-tab,
html.liquid-glass[data-theme-mode='dark'] .item-tile,
html.liquid-glass[data-theme-mode='dark'] .game-card,
html.liquid-glass[data-theme-mode='dark'] .social-card,
html.liquid-glass[data-theme-mode='dark'] .info-card,
html.liquid-glass[data-theme-mode='dark'] .share-expansion,
html.liquid-glass[data-theme-mode='dark'] .social-input,
html.liquid-glass[data-theme-mode='dark'] .chat-compose textarea,
html.liquid-glass[data-theme-mode='dark'] .bitrate-number,
html.liquid-glass[data-theme-mode='dark'] .search-input,
html.liquid-glass[data-theme-mode='dark'] .account-source select,
html.liquid-glass[data-theme-mode='dark'] .default-quality select,
html.liquid-glass[data-theme-mode='dark'] .lyrics-color-setting input,
html.liquid-glass[data-theme-mode='dark'] .quality-setting select,
html.liquid-glass[data-theme-mode='dark'] .sheet-body .opt,
html.liquid-glass[data-theme-mode='dark'] .message-bubble,
html.liquid-glass[data-theme-mode='dark'] .platform-chip,
html.liquid-glass[data-theme-mode='dark'] .duration-chip,
html.liquid-glass[data-theme-mode='dark'] .legend,
html.liquid-glass[data-theme-mode='dark'] .node-body {
  background: rgb(255 255 255 / 0.06);
  border-color: rgb(255 255 255 / 0.12);
}
}
</style>
