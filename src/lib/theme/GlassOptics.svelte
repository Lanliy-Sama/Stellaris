<script module>
  /**
   * 液态玻璃光学模型（Svelte 5 模块）—— 纯函数，不依赖 DOM。
   *
   * 把一块玻璃抽象成「平顶 + 四分之一椭圆滚边」的厚板，视线正交向下：
   *   · 几何   圆角矩形边缘是一圈滚边：水平半径 bevel、高度 height。
   *             内距 d（0 = 外缘）处的厚度 z(d) 与法线倾角 tilt(d) 由椭圆解析给出。
   *   · 折射   Snell 定律 sinθt = sinθi / n。光线进入滚边后向内偏折，
   *             在厚度 z 上累积的横向位移 Δ = z·tanθt —— 这就是透镜边缘把内侧画面
   *             「拉」到边缘的量，直接作为位移贴图的强度（不再是手调幂曲线）。
   *   · 色散   Cauchy 公式 n(λ) = A + B/λ²，由 d 线折射率与阿贝数确定，
   *             R/G/B 各自折射 → 边缘三色分离。
   *   · 反射   Fresnel 方程（非偏振精确解）。正交视角下反射向量的竖直分量决定
   *             映出的是「天空」还是「地面」—— 顶缘亮、底缘暗的来由。
   *   · 吸收   Beer–Lambert 定律 T = exp(−σ·ℓ)，ℓ 为玻璃内光程 ℓ = z / cosθt。
   *             滚边更薄 → 边缘环更通透，中心更乳浊。
   *   · 高光   GGX 微表面（Torrance–Sparrow）镜面反射。主光取自顶部偏左的高处
   *             （条形光源近似），补光取自右下低处；粗糙度唯一地决定高光宽度。
   *
   * 所有玻璃表面共享这一套模型，只是材质参数不同：
   *   clear 导航层 / regular 卡片 / prominent 浮层 / compact 小件。
   */
  const DEG = Math.PI / 180;
  const clamp = (v, lo, hi) => (v < lo ? lo : v > hi ? hi : v);
  const mix = (a, b, t) => a + (b - a) * t;
  const mixColor = (a, b, t) => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
  const normalize = (v) => {
    const length = Math.hypot(v[0], v[1], v[2]) || 1;
    return [v[0] / length, v[1] / length, v[2] / length];
  };

  /** d 线（587.6nm）折射率，取冕牌玻璃与聚合物之间，略低于 1.5 以柔化边缘 */
  export const GLASS_IOR = 1.48;
  /** 阿贝数：越小色散越强 */
  export const GLASS_ABBE = 44;
  /** 屏幕尺度上真实色散不足 1px，按此倍率放大到可见（iOS 同样做了艺术化放大） */
  const DISPERSION_GAIN = 7;
  /** 取 55° 入射角处的折射角正切之比作为三通道位移缩放 */
  const DISPERSION_REFERENCE_TILT = 55 * DEG;

  /* ---------- 材质：全部表面共用的四种 ---------- */
  export const GLASS_MATERIALS = {
    /* 导航层：清澈透镜 —— 几乎不磨砂，折射与高光最强 */
    clear: { bevel: 18, height: 40, blur: 2.4, roughness: 0.17, veil: 0.1, absorb: 0.02, reflect: 1 },
    /* 内容层卡片：中等磨砂，轻微乳浊 */
    regular: { bevel: 16, height: 36, blur: 11, roughness: 0.3, veil: 0.24, absorb: 0.05, reflect: 0.9 },
    /* 浮层（弹窗 / 面板）：高度磨砂，保证任意内容之上可读 */
    prominent: { bevel: 20, height: 30, blur: 22, roughness: 0.42, veil: 0.5, absorb: 0.08, reflect: 0.8 },
    /* 小件（标签 / 输入 / 气泡）：窄边带 */
    compact: { bevel: 8, height: 18, blur: 6, roughness: 0.24, veil: 0.16, absorb: 0.03, reflect: 0.9 },
  };

  /* ---------- 环境：屏幕空间的照明与明暗自适应 ---------- */
  const ENVIRONMENT = {
    light: {
      key: normalize([-0.42, -0.78, 0.86]),
      keyGain: 1,
      fill: normalize([0.62, 0.66, 0.3]),
      fillGain: 0.22,
      sky: [255, 255, 255],
      skyGain: 0.92,
      ground: [112, 118, 132],
      veil: [255, 255, 255],
      veilGain: 1,
    },
    dark: {
      key: normalize([-0.42, -0.78, 0.86]),
      keyGain: 0.8,
      fill: normalize([0.62, 0.66, 0.3]),
      fillGain: 0.16,
      sky: [255, 255, 255],
      skyGain: 0.44,
      ground: [0, 0, 0],
      veil: [20, 22, 28],
      veilGain: 1.2,
    },
  };

  /** 四条边与四个角的单位外法线（屏幕坐标，y 向下） */
  const EDGE_NORMALS = {
    t: [0, -1],
    b: [0, 1],
    l: [-1, 0],
    r: [1, 0],
    tl: [-Math.SQRT1_2, -Math.SQRT1_2],
    tr: [Math.SQRT1_2, -Math.SQRT1_2],
    bl: [-Math.SQRT1_2, Math.SQRT1_2],
    br: [Math.SQRT1_2, Math.SQRT1_2],
  };

  /* ==================== 基础光学 ==================== */

  /** Cauchy 色散 n(λ) = A + B/λ²：由 d 线折射率与阿贝数 V = (n_d − 1)/(n_F − n_C) 确定 */
  export function indexOfRefraction(ior = GLASS_IOR, abbe = GLASS_ABBE) {
    const f = 486.1;
    const c = 656.3;
    const d = 587.6;
    const b = (ior - 1) / abbe / (1 / (f * f) - 1 / (c * c));
    const a = ior - b / (d * d);
    const at = (nm) => a + b / (nm * nm);
    return { r: at(611), g: at(549), b: at(464) };
  }

  /** 非偏振光 Fresnel 反射率（精确解），入射角余弦 ci */
  export function fresnelByCosine(ci, n = GLASS_IOR) {
    const si = Math.sqrt(Math.max(0, 1 - ci * ci));
    const st = si / n;
    if (st >= 1) return 1;
    const ct = Math.sqrt(1 - st * st);
    const rs = (ci - n * ct) / (ci + n * ct);
    const rp = (ct - n * ci) / (ct + n * ci);
    return 0.5 * (rs * rs + rp * rp);
  }

  /** Snell 折射：法线倾角 tilt（= 入射角），返回玻璃内折射角的正切 */
  export function refractionTangent(tilt, n = GLASS_IOR) {
    const s = Math.sin(tilt) / n;
    return s >= 1 ? 0 : s / Math.sqrt(1 - s * s);
  }

  /** 三通道位移缩放（G = 1）：色散经 DISPERSION_GAIN 放大到屏幕上可见 */
  export function dispersionScales(ior = GLASS_IOR, abbe = GLASS_ABBE) {
    const n = indexOfRefraction(ior, abbe);
    const g = refractionTangent(DISPERSION_REFERENCE_TILT, n.g);
    const lift = (value) => 1 + (value / g - 1) * DISPERSION_GAIN;
    return { r: lift(refractionTangent(DISPERSION_REFERENCE_TILT, n.r)), g: 1, b: lift(refractionTangent(DISPERSION_REFERENCE_TILT, n.b)) };
  }

  /**
   * 边缘剖面采样：内距 d 处（0 = 外缘，bevel = 滚边内端）。
   * u 从外缘的 1 递减到内端的 0，厚度 z = height·√(1 − u²)，斜率 dz/dd = (height/bevel)·u/√(1 − u²)。
   */
  export function edgeSample(d, material, n = GLASS_IOR) {
    const { bevel, height } = material;
    const u = clamp((bevel - d) / bevel, 0, 1);
    const thickness = height * Math.sqrt(1 - u * u);
    /* 外缘处椭圆切线竖直，按 80° 截断（掠射光在真实玻璃里也会被倒角吃掉） */
    const slope = u < 1e-3 ? 0 : Math.min((height / bevel) * (u / Math.sqrt(1 - u * u)), Math.tan(80 * DEG));
    const tilt = Math.atan(slope);
    const cosTilt = Math.cos(tilt);
    const sinT = Math.sin(tilt) / n;
    const cosT = Math.sqrt(Math.max(0, 1 - sinT * sinT));
    return {
      d,
      u,
      thickness,
      tilt,
      cosTilt,
      /* Snell：在厚度上累积的横向折射位移 */
      displacement: (thickness * sinT) / cosT,
      reflectance: fresnelByCosine(cosTilt, n),
      /* Beer–Lambert 的光程：ℓ = z / cosθt */
      path: thickness / cosT,
    };
  }

  /** 该材质在边缘带内的最大折射位移（位移贴图的量程） */
  export function maxDisplacement(material, n = GLASS_IOR) {
    let peak = 0;
    for (let i = 0; i <= 64; i++) {
      peak = Math.max(peak, edgeSample((material.bevel * i) / 64, material, n).displacement);
    }
    return peak;
  }

  /** GGX 微表面镜面反射（Torrance–Sparrow）。正交视角 NdotV = 1。 */
  function ggx(tilt, nx, ny, light, roughness) {
    /* 条形光源近似：只取光照方向在该表面朝向上的投影 */
    const projection = light[0] * nx + light[1] * ny;
    if (projection <= 0 || tilt <= 0) return 0;
    const lx = projection * nx;
    const ly = projection * ny;
    const lz = light[2];
    const halfLength = Math.hypot(lx, ly, 1 + lz);
    const sinTilt = Math.sin(tilt);
    const cosTilt = Math.cos(tilt);
    const ndh = Math.max(0, (sinTilt * (lx * nx + ly * ny) + cosTilt * (1 + lz)) / halfLength);
    const ndl = Math.max(0, sinTilt * projection + cosTilt * lz);
    if (ndl <= 0) return 0;
    const a = roughness * roughness;
    const a2 = a * a;
    const denominator = ndh * ndh * (a2 - 1) + 1;
    const distribution = a2 / (Math.PI * denominator * denominator);
    const smith = (x) => (2 * x) / (x + Math.sqrt(a2 + (1 - a2) * x * x));
    /* 菲涅尔项按半向量角取值 */
    return ((distribution * smith(ndl) * smith(1)) / (4 * ndl)) * fresnelByCosine(ndh);
  }

  /** 某朝向表面上的镜面高光（主光 + 补光），已按曝光截断到 [0, 1] */
  function specular(tilt, nx, ny, env, material) {
    const key = ggx(tilt, nx, ny, env.key, material.roughness) * env.keyGain;
    const fill = ggx(tilt, nx, ny, env.fill, material.roughness * 1.6) * env.fillGain;
    return Math.min(1, key + fill);
  }

  /* ==================== 叠层（CSS 渐变停靠点） ==================== */

  /**
   * 内距 d 处的叠层颜色：把乳浊、环境反射、吸收、镜面高光合成为单层 "over"。
   * out = 底色·T·(1 − 乳浊)·(1 − 反射) + 环境·反射 + 高光，等价于以 alpha 合成一帧。
   */
  function overlayStop(d, material, env, nx, ny) {
    const s = edgeSample(d, material);
    const thicknessRatio = material.height > 0 ? s.thickness / material.height : 0;
    /* 正交视角：反射向量 R = 2(N·V)N − V，竖直分量 = sin(2·tilt)·ny */
    const up = -Math.sin(2 * s.tilt) * ny;
    const skyMix = clamp(0.5 + 0.62 * up, 0, 1);
    const radiance = mixColor(
      env.ground.map((c) => c * 1),
      env.sky.map((c) => c * env.skyGain),
      skyMix
    );
    const reflect = s.reflectance * material.reflect;
    /* 滚边比中心更通透：乳浊只在滚边内端与中心体衔接（u = 0），越靠外缘越把画面
     * 留给折射与反射 —— 边缘看到的是被玻璃折弯的背景本身，而不是一层白边 */
    const veilAlpha = material.veil * env.veilGain * thicknessRatio * (0.3 + 0.7 * (1 - s.u));
    /* Beer–Lambert：参考光程 height 处的透射率为 (1 − absorb) */
    const transmittance = Math.pow(1 - material.absorb, s.path / material.height);
    const alpha = 1 - transmittance * (1 - veilAlpha) * (1 - reflect);
    const color = [0, 0, 0];
    if (alpha > 1e-4) {
      for (let c = 0; c < 3; c++) {
        color[c] = (env.veil[c] * veilAlpha + radiance[c] * reflect) / alpha;
      }
    }
    /* 镜面高光叠在最上面（滤色后并入同一层） */
    const sheen = specular(s.tilt, nx, ny, env, material) * (1 - alpha);
    const outAlpha = alpha + sheen;
    const out = [0, 0, 0];
    if (outAlpha > 1e-4) {
      for (let c = 0; c < 3; c++) out[c] = (color[c] * alpha + 255 * sheen) / outAlpha;
    }
    return rgba(out, outAlpha);
  }

  const rgba = (color, alpha) =>
    `rgba(${Math.round(clamp(color[0], 0, 255))} ${Math.round(clamp(color[1], 0, 255))} ${Math.round(
      clamp(color[2], 0, 255)
    )} / ${Math.round(clamp(alpha, 0, 1) * 1000) / 1000})`;

  /**
   * 主光高光在清晰材质上只有 1–2px 宽，等距采样会漏掉峰值。
   * 这里沿内距细分找出光晕 / 光核的范围，返回需补插的内距点。
   */
  function highlightSamples(material, env, nx, ny) {
    const steps = 240;
    const values = [];
    let peak = 0;
    for (let i = 0; i <= steps; i++) {
      const d = (material.bevel * i) / steps;
      const value = specular(edgeSample(d, material).tilt, nx, ny, env, material);
      values.push(value);
      peak = Math.max(peak, value);
    }
    if (peak < 0.06) return null;
    const peakIndex = values.indexOf(peak);
    const expand = (threshold) => {
      let low = peakIndex;
      let high = peakIndex;
      while (low > 0 && values[low - 1] >= threshold) low--;
      while (high < steps && values[high + 1] >= threshold) high++;
      return [low, high];
    };
    const [haloLow, haloHigh] = expand(0.035);
    const [coreLow, coreHigh] = expand(Math.min(0.5, peak * 0.5));
    const at = (i) => (material.bevel * i) / steps;
    return {
      range: [at(haloLow), at(haloHigh)],
      extra: [at(haloLow), at(coreLow), at(peakIndex), at(coreHigh), at(haloHigh)],
    };
  }

  /** 一条边 / 一个角的完整停靠点：[内距, 颜色] 列表，内距由外缘向内递增 */
  function edgeSamples(material, env, edge) {
    const [nx, ny] = EDGE_NORMALS[edge];
    const count = 16;
    const points = [];
    const highlight = highlightSamples(material, env, nx, ny);
    for (let i = 0; i <= count; i++) {
      const d = (material.bevel * i) / count;
      /* 落在光晕内部的等距点会让渐变在峰值处凹陷，交给细分的补插点 */
      if (highlight && d > highlight.range[0] + 1e-6 && d < highlight.range[1] - 1e-6) continue;
      points.push(d);
    }
    if (highlight) points.push(...highlight.extra);
    const unique = [...new Set(points.map((d) => Math.round(d * 1000) / 1000))].sort((a, b) => a - b);
    return unique.map((d) => [d, overlayStop(d, material, env, nx, ny)]);
  }

  /** 直边用：停靠位置 = bevel × (d / bevel)，渐变条带宽恰为 bevel */
  function stripStops(material, env, edge) {
    return edgeSamples(material, env, edge)
      .map(([d, color]) => `${color} calc(var(--lg-bevel) * ${Math.round((d / material.bevel) * 10000) / 10000})`)
      .join(', ');
  }

  /** 圆角用：以圆角圆心为原点的径向渐变，位置 = r − d（由内向外），内侧保持透明 */
  function cornerStops(material, env, edge) {
    const inner = `calc(var(--lg-r) - var(--lg-bevel))`;
    const head = `rgba(0 0 0 / 0) 0px, rgba(0 0 0 / 0) ${inner}`;
    const body = edgeSamples(material, env, edge)
      .reverse()
      .map(
        ([d, color]) =>
          `${color} calc(var(--lg-r) - var(--lg-bevel) * ${Math.round((d / material.bevel) * 10000) / 10000})`
      );
    return `${head}, ${body.join(', ')}`;
  }

  /** 中心体：厚度满额处的乳浊（顶部受光略亮，向下渐暗） */
  function bodyColors(material, env) {
    const veilAlpha = material.veil * env.veilGain;
    const alpha = 1 - (1 - material.absorb) * (1 - veilAlpha);
    const color = [0, 0, 0];
    for (let c = 0; c < 3; c++) color[c] = (env.veil[c] * veilAlpha) / alpha;
    const top = rgba(color, Math.min(1, alpha * 1.18));
    const bottom = rgba(color, alpha * 0.86);
    return { top, bottom };
  }

  /**
   * 生成整套主题变量（亮 / 暗两套）：
   *   --lgo-<mode>-<material>-<edge>     直边停靠点
   *   --lgo-<mode>-<material>-<edge>-c    圆角停靠点
   *   --lgo-<mode>-<material>-body        中心体渐变
   *
   * 注意：停靠点里含 var(--lg-bevel) / var(--lg-r)，而自定义属性中的 var() 是在
   * 「声明所在元素」上就地替换的 —— 这两个变量是每个玻璃元素各自量出来的，
   * 所以这些声明必须落在玻璃元素自己匹配的规则上，不能挂在 html 上再继承。
   * @param mode 只要一种模式时传 'light' / 'dark'，不传则两套都生成
   */
  export function buildGlassVariables(mode = '') {
    const declarations = [];
    for (const [name, env] of Object.entries(ENVIRONMENT)) {
      if (mode && name !== mode) continue;
      for (const [materialKey, material] of Object.entries(GLASS_MATERIALS)) {
        for (const edge of Object.keys(EDGE_NORMALS)) {
          declarations.push(`--lgo-${name}-${materialKey}-${edge}: ${stripStops(material, env, edge)};`);
          declarations.push(`--lgo-${name}-${materialKey}-${edge}-c: ${cornerStops(material, env, edge)};`);
        }
        const body = bodyColors(material, env);
        declarations.push(
          `--lgo-${name}-${materialKey}-body: linear-gradient(to bottom, ${body.top}, ${body.bottom});`
        );
      }
    }
    return declarations.join('\n');
  }

  /* ==================== 透镜位移贴图 ==================== */

  /**
   * 圆角矩形的内距与单位外法线（标准 SDF 取负）。
   * 返回 [d, nx, ny]；元素之外 d 为负。
   */
  export function insetField(x, y, w, h, r) {
    const cx = w / 2;
    const cy = h / 2;
    const qx = Math.abs(x - cx) - (w / 2 - r);
    const qy = Math.abs(y - cy) - (h / 2 - r);
    const ax = Math.max(qx, 0);
    const ay = Math.max(qy, 0);
    const d = r - Math.hypot(ax, ay) - Math.min(Math.max(qx, qy), 0);
    let nx = 0;
    let ny = 0;
    if (qx > 0 && qy > 0) {
      const length = Math.hypot(ax, ay) || 1;
      nx = ((ax / length) * (x < cx ? -1 : 1));
      ny = ((ay / length) * (y < cy ? -1 : 1));
    } else if (qx > qy) {
      nx = x < cx ? -1 : 1;
    } else {
      ny = y < cy ? -1 : 1;
    }
    return [d, nx, ny];
  }

  /**
   * 位移贴图的一行：R / G = 归一化位移（128 = 不位移），A = 边缘带权重。
   * 采样点向内偏移 Δ = z·tanθt（Snell 折射位移），方向沿 −外法线。
   * @param excluded 连着屏幕边界、不参与光学的直边：'lr'（通栏的左右）、'l'（侧栏的左侧）等
   */
  export function lensRow(pixels, row, mapW, mapH, w, h, r, material, range, excluded = '') {
    const { bevel } = material;
    const span = 2 * range;
    for (let i = 0; i < mapW; i++) {
      const x = ((i + 0.5) * w) / mapW;
      const y = ((row + 0.5) * h) / mapH;
      const offset = (row * mapW + i) * 4;
      const [d, nx, ny] = insetField(x, y, w, h, r);
      /* 屏幕边界上的那条边不生成折射环（圆角处法线是斜的，不受影响） */
      const boundary =
        (excluded.includes('l') && nx < -0.9) ||
        (excluded.includes('r') && nx > 0.9) ||
        (excluded.includes('t') && ny < -0.9) ||
        (excluded.includes('b') && ny > 0.9);
      const weight = d > 0 && d < bevel && !boundary ? Math.min(1, (1 - d / bevel) / 0.82) : 0;
      if (weight <= 0) {
        /* 中心与界外：不位移、不显示折射环 */
        pixels[offset] = 128;
        pixels[offset + 1] = 128;
        pixels[offset + 2] = 128;
        pixels[offset + 3] = 0;
        continue;
      }
      const displacement = edgeSample(d, material).displacement;
      const amount = (displacement / span) * weight;
      pixels[offset] = Math.round(128 - 127 * amount * nx);
      pixels[offset + 1] = Math.round(128 - 127 * amount * ny);
      pixels[offset + 2] = 128;
      /* 越靠外缘权重越高，向内平滑交给磨砂 */
      pixels[offset + 3] = Math.round(255 * weight * weight * (3 - 2 * weight));
    }
  }

  /* ==================== 滤镜 ==================== */

  const xml = (value) => String(value).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

  /** 饱和度 + 亮度传递矩阵（feColorMatrix 的 4×5，行优先）：作用在磨砂后的背景上 */
  export function vibrancyMatrix(saturation, brightness) {
    const lr = 0.213;
    const lg = 0.715;
    const lb = 0.072;
    const s = saturation;
    const rows = [
      [lr + (1 - lr) * s, lg * (1 - s), lb * (1 - s)],
      [lr * (1 - s), lg + (1 - lg) * s, lb * (1 - s)],
      [lr * (1 - s), lg * (1 - s), lb + (1 - lb) * s],
    ];
    return rows
      .map((row) => `${row.map((value) => value.toFixed(4)).join(' ')} 0 ${brightness.toFixed(4)}`)
      .concat('0 0 0 1 0')
      .join('   ');
  }

  /**
   * 透镜滤镜：磨砂（表面粗糙度）→ 振奋度 → 三通道色散折射 → 折射环与磨砂体合成。
   * @param mapHref 位移贴图（data URL）
   * @param range   位移量程（= 最大折射位移，贴图按 ±range 归一化）
   */
  export function lensFilter({ id, w, h, blur, mapHref, range, scales, margin, saturation = 1.35, brightness = 0 }) {
    const channel = (name, input, row) =>
      `<feColorMatrix in="${input}" type="matrix" values="${row} 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0" result="${name}"/>`;
    const pass = (name, scale) =>
      `<feDisplacementMap in="SourceGraphic" in2="map" scale="${(2 * range * scale).toFixed(2)}" xChannelSelector="R" yChannelSelector="G" result="${name}"/>`;
    return `<filter id="${id}" filterUnits="userSpaceOnUse" x="${-margin}" y="${-margin}" width="${w + 2 * margin}" height="${h + 2 * margin}" color-interpolation-filters="sRGB">`
      + `<feGaussianBlur in="SourceGraphic" stdDeviation="${blur}" result="frost"/>`
      + `<feColorMatrix in="frost" type="matrix" values="${vibrancyMatrix(saturation, brightness)}" result="body"/>`
      + `<feImage href="${xml(mapHref)}" x="0" y="0" width="${w}" height="${h}" preserveAspectRatio="none" result="map"/>`
      + pass('dr', scales.r) + pass('dg', scales.g) + pass('db', scales.b)
      + channel('cr', 'dr', '1 0 0 0 0') + channel('cg', 'dg', '0 1 0 0 0') + channel('cb', 'db', '0 0 1 0 0')
      + `<feComposite in="cr" in2="cg" operator="arithmetic" k1="0" k2="1" k3="1" k4="0" result="crg"/>`
      + `<feComposite in="crg" in2="cb" operator="arithmetic" k1="0" k2="1" k3="1" k4="0" result="lens"/>`
      + `<feComposite in="lens" in2="map" operator="in" result="ring"/>`
      + `<feMerge><feMergeNode in="body"/><feMergeNode in="ring"/></feMerge>`
      + `</filter>`;
  }
</script>
