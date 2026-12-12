// APK 体检：原生库 / ABI、启动器图标（尺寸 / 覆盖率 / 平均色 / 缩略色块）。
// 纯 Node 实现（内置 zlib + unzip），只读分析、不引入任何依赖；结果打到 CI 日志，
// 用于在没有本地环境时核对「ABI 是否齐全」「启动器图标是不是默认图标」。
import { execFileSync } from 'node:child_process';
import { inflateSync } from 'node:zlib';

const apk = process.argv[2];
const aapt2 = process.argv[3];
if (!apk) {
  console.error('用法: node apk-inspect.mjs <apk> [aapt2 路径]');
  process.exit(2);
}

const sh = (args) => execFileSync(args[0], args.slice(1), { maxBuffer: 256 << 20 });

// unzip -l 行："   36436845  2024-01-01 00:00   lib/arm64-v8a/x.so"
const entries = [];
for (const line of sh(['unzip', '-l', apk]).toString('utf8').split(/\r?\n/)) {
  const m = /^\s*(\d+)\s+\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}\s+(.+?)\s*$/.exec(line);
  if (m && !m[2].endsWith('/')) entries.push({ size: Number(m[1]), name: m[2] });
}

const soFiles = entries.filter((e) => /^lib\/[^/]+\/[^/]+\.so$/.test(e.name));
const abis = [...new Set(soFiles.map((e) => e.name.split('/')[1]))];
console.log('--- 原生库 / ABI ---');
for (const e of soFiles) console.log(`  ${String(e.size).padStart(10)}  ${e.name}`);
console.log(`ABI: ${abis.join(', ') || '(无原生库)'}`);

/** 8bit 非隔行 PNG → RGBA。aapt2 可能保留调色板 / 灰度，这里全部展开。 */
function decodePng(buf) {
  if (buf.length < 24 || buf.readUInt32BE(0) !== 0x89504e47) throw new Error('非 PNG');
  let p = 8;
  let w = 0;
  let h = 0;
  let depth = 0;
  let ct = 0;
  let interlace = 0;
  let plte = null;
  let trns = null;
  const idat = [];
  while (p + 12 <= buf.length) {
    const len = buf.readUInt32BE(p);
    const type = buf.toString('latin1', p + 4, p + 8);
    const data = buf.subarray(p + 8, p + 8 + len);
    if (type === 'IHDR') {
      w = data.readUInt32BE(0);
      h = data.readUInt32BE(4);
      depth = data[8];
      ct = data[9];
      interlace = data[12];
    } else if (type === 'PLTE') plte = data;
    else if (type === 'tRNS') trns = data;
    else if (type === 'IDAT') idat.push(data);
    else if (type === 'IEND') break;
    p += 12 + len;
  }
  if (depth !== 8 || interlace !== 0) throw new Error(`不支持的 PNG（bit=${depth} interlace=${interlace}）`);
  const channels = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[ct];
  if (!channels) throw new Error(`未知颜色类型 ${ct}`);
  const raw = inflateSync(Buffer.concat(idat));
  const stride = w * channels;
  const out = Buffer.alloc(w * h * 4);
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < h; y++) {
    const filter = raw[y * (stride + 1)];
    const cur = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let i = 0; i < stride; i++) {
      const a = i >= channels ? cur[i - channels] : 0;
      const b = prev[i];
      const c = i >= channels ? prev[i - channels] : 0;
      let v = cur[i];
      if (filter === 1) v += a;
      else if (filter === 2) v += b;
      else if (filter === 3) v += (a + b) >> 1;
      else if (filter === 4) {
        const q = a + b - c;
        const pa = Math.abs(q - a);
        const pb = Math.abs(q - b);
        const pc = Math.abs(q - c);
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      cur[i] = v & 255;
    }
    for (let x = 0; x < w; x++) {
      const o = (y * w + x) * 4;
      if (ct === 6) {
        out[o] = cur[x * 4];
        out[o + 1] = cur[x * 4 + 1];
        out[o + 2] = cur[x * 4 + 2];
        out[o + 3] = cur[x * 4 + 3];
      } else if (ct === 2) {
        out[o] = cur[x * 3];
        out[o + 1] = cur[x * 3 + 1];
        out[o + 2] = cur[x * 3 + 2];
        out[o + 3] = 255;
      } else if (ct === 3) {
        const i = cur[x];
        out[o] = plte[i * 3];
        out[o + 1] = plte[i * 3 + 1];
        out[o + 2] = plte[i * 3 + 2];
        out[o + 3] = trns && i < trns.length ? trns[i] : 255;
      } else if (ct === 0) {
        out[o] = out[o + 1] = out[o + 2] = cur[x];
        out[o + 3] = 255;
      } else {
        out[o] = out[o + 1] = out[o + 2] = cur[x * 2];
        out[o + 3] = cur[x * 2 + 1];
      }
    }
    prev = cur;
  }
  return { w, h, data: out };
}

const hex = (r, g, b) =>
  '#' + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');

/** 覆盖率 / 平均色（预乘 alpha）/ HSV：覆盖率与色相用于品牌断言 */
function measure(img) {
  let r = 0;
  let g = 0;
  let b = 0;
  let a = 0;
  let covered = 0;
  const n = img.w * img.h;
  for (let i = 0; i < n; i++) {
    const al = img.data[i * 4 + 3];
    r += img.data[i * 4] * al;
    g += img.data[i * 4 + 1] * al;
    b += img.data[i * 4 + 2] * al;
    a += al;
    if (al > 16) covered++;
  }
  const avg = a ? [r / a, g / a, b / a] : [0, 0, 0];
  const [rr, gg, bb] = avg.map((v) => v / 255);
  const max = Math.max(rr, gg, bb);
  const min = Math.min(rr, gg, bb);
  const d = max - min;
  let hue = 0;
  if (d > 0) {
    if (max === rr) hue = ((gg - bb) / d) % 6;
    else if (max === gg) hue = (bb - rr) / d + 2;
    else hue = (rr - gg) / d + 4;
    hue *= 60;
    if (hue < 0) hue += 360;
  }
  return {
    coverage: covered / n,
    avg: avg.map((v) => Math.round(v)),
    hue,
    saturation: max ? d / max : 0,
    brightness: max,
  };
}

/** cols×rows 网格平均色（预乘 alpha），透明格子留空 —— 肉眼在日志里即可辨认图形主色 */
function grid(img, cols = 10) {
  const rows = Math.max(1, Math.round((cols * img.h) / img.w));
  const lines = [];
  for (let gy = 0; gy < rows; gy++) {
    let line = '      ';
    for (let gx = 0; gx < cols; gx++) {
      const x0 = Math.floor((gx * img.w) / cols);
      const x1 = Math.max(x0 + 1, Math.floor(((gx + 1) * img.w) / cols));
      const y0 = Math.floor((gy * img.h) / rows);
      const y1 = Math.max(y0 + 1, Math.floor(((gy + 1) * img.h) / rows));
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      let n = 0;
      for (let y = y0; y < y1; y++) {
        for (let x = x0; x < x1; x++) {
          const o = (y * img.w + x) * 4;
          const al = img.data[o + 3];
          r += img.data[o] * al;
          g += img.data[o + 1] * al;
          b += img.data[o + 2] * al;
          a += al;
          n++;
        }
      }
      line += a / n / 255 < 0.06 ? ' ......' : ' ' + hex(r / a, g / a, b / a);
    }
    lines.push(line);
  }
  return lines.join('\n');
}

// 混淆后的资源名（res/3H.png）→ 资源名 + 限定符：解析 aapt2 dump resources
// 同时记录 资源 ID → 资源名，供二进制 XML 里的数字引用解析
const names = new Map();
const resourceIds = new Map();
if (aapt2) {
  const dump = sh([aapt2, 'dump', 'resources', apk]).toString('utf8');
  let current = '';
  for (const line of dump.split(/\r?\n/)) {
    const res = /resource 0x([0-9a-f]+) (\S+)/.exec(line);
    if (res) {
      current = res[2];
      resourceIds.set(Number.parseInt(res[1], 16), current);
      continue;
    }
    const f = /\((\S+)\) \(file\) (res\/\S+)/.exec(line);
    if (f && current) names.set(f[2], `${current} (${f[1]})`);
  }
}

/**
 * 二进制 XML（AXML）解析：APK 里的 XML 都是编译后的二进制，资源引用只存数字 ID。
 * 这里只取元素名与属性，引用按 aapt2 的资源表还原成 @type/name。
 */
function parseBinaryXml(buf) {
  const u16 = (offset) => buf.readUInt16LE(offset);
  const u32 = (offset) => buf.readUInt32LE(offset);
  let strings = [];
  const stringAt = (index) =>
    index === 0xffffffff ? null : (strings[index] ?? `#string:${index}`);
  const elements = [];
  let depth = 0;
  let position = u16(2);
  const end = Math.min(buf.length, u32(4));
  while (position + 8 <= end) {
    const type = u16(position);
    const headerSize = u16(position + 2);
    const size = u32(position + 4);
    if (size < 8) break;
    if (type === 0x0001) {
      /* ResStringPool */
      const count = u32(position + 8);
      const utf8 = (u32(position + 16) & 0x100) !== 0;
      const start = position + u32(position + 20);
      strings = [];
      for (let i = 0; i < count; i++) {
        let cursor = start + u32(position + headerSize + i * 4);
        if (utf8) {
          const decodeLength = () => {
            const first = buf[cursor++];
            return first & 0x80 ? ((first & 0x7f) << 8) | buf[cursor++] : first;
          };
          decodeLength(); // 字符数（按码点），字节长度另存
          const length = decodeLength();
          strings.push(buf.toString('utf8', cursor, cursor + length));
        } else {
          let length = u16(cursor);
          cursor += 2;
          if (length & 0x8000) {
            length = ((length & 0x7fff) << 16) | u16(cursor);
            cursor += 2;
          }
          strings.push(buf.toString('utf16le', cursor, cursor + length * 2));
        }
      }
    } else if (type === 0x0102) {
      /* RES_XML_START_ELEMENT_TYPE：节点头之后紧跟 attrExt */
      const ext = position + headerSize;
      const attributeStart = u16(ext + 8);
      const attributeSize = u16(ext + 10) || 20;
      const attributeCount = u16(ext + 12);
      const attributes = {};
      for (let i = 0; i < attributeCount; i++) {
        const attribute = ext + attributeStart + i * attributeSize;
        const dataType = buf[attribute + 15];
        const data = u32(attribute + 16);
        const value =
          dataType === 0x01
            ? `@${resourceIds.get(data) ?? `0x${data.toString(16).padStart(8, '0')}`}`
            : dataType === 0x03
              ? stringAt(data)
              : dataType === 0x12
                ? Boolean(data)
                : data;
        /* 属性名在字符串池里不带前缀（命名空间另存），这里补回 android: 便于阅读 */
        attributes[stringAt(u32(attribute)) ? `android:${stringAt(u32(attribute + 4))}` : stringAt(u32(attribute + 4))] = value;
      }
      elements.push({ name: stringAt(u32(ext + 4)), attributes, depth });
      depth++;
    } else if (type === 0x0103) {
      /* RES_XML_END_ELEMENT_TYPE */
      depth--;
    }
    position += size;
  }
  return elements;
}

console.log('--- 启动器图标 ---');
const assertBrand = process.argv.includes('--assert-brand');
const brandChecks = [];
let shown = 0;
for (const e of entries) {
  const label = names.get(e.name) || e.name;
  if (!e.name.startsWith('res/') || !e.name.endsWith('.png')) continue;
  if (!/launcher/.test(label)) continue;
  const buf = sh(['unzip', '-p', apk, e.name]);
  console.log(`\n${label}  ← ${e.name}（${e.size} 字节）`);
  try {
    const img = decodePng(buf);
    const { coverage, avg, hue, saturation, brightness } = measure(img);
    console.log(`  ${img.w}×${img.h}  覆盖率=${coverage.toFixed(2)} 平均色=${hex(...avg)} 色相=${hue.toFixed(0)}°`);
    console.log(grid(img));
    brandChecks.push({ label, coverage, avg, hue, saturation, brightness });
    shown++;
  } catch (err) {
    console.log(`  解码失败: ${err.message}`);
    brandChecks.push({ label, error: err.message });
  }
  if (shown >= 16) {
    console.log('（其余图标省略）');
    break;
  }
}

for (const [file, label] of names) {
  if (!/launcher/.test(label) || !file.endsWith('.xml')) continue;
  console.log(`\n${label}  ← ${file}`);
  const xml = sh(['unzip', '-p', apk, file]);
  const elements = parseBinaryXml(xml);
  for (const element of elements) {
    const attrs = Object.entries(element.attributes)
      .map(([key, value]) => `${key}=${typeof value === 'string' && value.startsWith('@') ? value : JSON.stringify(value)}`)
      .join(' ');
    console.log(`${'  '.repeat(1 + element.depth)}<${element.name}${attrs ? ` ${attrs}` : ''}>`);
  }
  brandChecks.push({ label, elements });
}

/* 品牌断言：Stellaris 图标 = 青→蓝对角渐变（色相 175°~222°）+ 白色节点标。
 * Tauri 模板默认图标是青 + 黄双色的 Tauri logo，且没有自适应图标分层 —— 两者都会在这里被拦下。 */
if (assertBrand) {
  const failures = [];
  const flat = brandChecks
    .filter((c) => /mipmap\/ic_launcher \(/.test(c.label) && c.elements)
    .flatMap((c) => c.elements);
  const adaptiveIndex = flat.findIndex((element) => element.name === 'adaptive-icon');
  /* 各层的资源引用：既认 Tauri 生成的子元素写法 <background android:drawable="…"/>，
   * 也认属性写法 <adaptive-icon android:background="…"/> */
  const layers = new Map();
  if (adaptiveIndex >= 0) {
    const root = flat[adaptiveIndex];
    for (const [name, value] of Object.entries(root.attributes)) {
      if (typeof value === 'string') layers.set(name.replace(/^android:/, ''), value);
    }
    for (const element of flat.slice(adaptiveIndex + 1)) {
      if (element.depth !== root.depth + 1) break;
      layers.set(element.name, element.attributes['android:drawable'] ?? Object.values(element.attributes)[0]);
    }
  }
  if (adaptiveIndex < 0) {
    failures.push('缺少 mipmap-anydpi-v26/ic_launcher.xml 里的 <adaptive-icon>：Android 8+ 只会显示旧版位图');
  } else {
    for (const layer of ['foreground', 'background']) {
      const value = layers.get(layer);
      if (value !== `@mipmap/ic_launcher_${layer}`) {
        failures.push(`自适应图标 ${layer} 层 = ${value}（应为 @mipmap/ic_launcher_${layer}）`);
      }
    }
  }
  for (const c of brandChecks) {
    if (c.elements != null || c.error) continue;
    if (/ic_launcher_foreground|ic_launcher_monochrome/.test(c.label)) {
      if (c.coverage < 0.06 || c.coverage > 0.4) failures.push(`${c.label} 前景覆盖率异常: ${c.coverage.toFixed(2)}`);
      if (Math.min(...c.avg) < 225) failures.push(`${c.label} 前景不是白色节点标: ${hex(...c.avg)}`);
    } else if (/ic_launcher/.test(c.label)) {
      if (c.hue < 165 || c.hue > 235) failures.push(`${c.label} 不是品牌渐变色: ${hex(...c.avg)}（色相 ${c.hue.toFixed(0)}°）`);
      if (c.saturation < 0.4) failures.push(`${c.label} 饱和度过低: ${c.saturation.toFixed(2)}`);
      if (/ic_launcher \(/.test(c.label) && c.coverage < 0.55) failures.push(`${c.label} 覆盖率过低: ${c.coverage.toFixed(2)}`);
      if (/ic_launcher_background/.test(c.label) && c.coverage < 0.98) failures.push(`${c.label} 背景层应满版: ${c.coverage.toFixed(2)}`);
    }
  }
  console.log('\n--- 品牌断言 ---');
  if (failures.length) {
    for (const f of failures) console.log(`  ✗ ${f}`);
    console.error(`启动器图标校验失败（${failures.length} 项）`);
    process.exit(1);
  }
  console.log('  ✓ 自适应图标分层齐全，渐变与节点标均为 Stellaris 品牌色');
}
