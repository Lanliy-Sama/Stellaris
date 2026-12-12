// Stellaris 品牌图标生成器（纯 Node：SDF 渲染 + 手写 PNG 编码，无第三方依赖）。
// 一次生成四件套，全部落在 src-tauri/installer/assets/（CI 产物目录，不入库）：
//   stellaris-icon.png             圆角渐变瓷砖 + 白色节点标（桌面 / 安装器 / 默认图标源）
//   stellaris-icon-android-fg.png  Android 自适应图标前景层：透明底 + 居中的白色节点标
//   stellaris-icon-android-bg.png  Android 自适应图标背景层：满版对角渐变
//   stellaris-icon.json            `tauri icon` 清单，把上面的图层组合成各平台启动图标
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';

const size = 1024;
const center = size / 2;
const root = path.resolve(import.meta.dirname, '../..');
const output = path.join(root, 'src-tauri/installer/assets');
fs.mkdirSync(output, { recursive: true });

function roundedRectDistance(x, y, cx, cy, half, radius) {
  const qx = Math.abs(x - cx) - (half - radius);
  const qy = Math.abs(y - cy) - (half - radius);
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - radius;
}
function segmentDistance(px, py, x1, y1, x2, y2) {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const t = Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / (dx * dx + dy * dy)));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}
function coverage(distance, feather = 1.4) {
  return Math.max(0, Math.min(1, 0.5 - distance / feather));
}
function mix(a, b, t) {
  return Math.round(a + (b - a) * t);
}

/* ---------- 节点标几何（瓷砖设计坐标系，1024 版面） ---------- */
const markScale = 470 / 400;
const tileHalf = 400 * markScale;
const tileRadius = 190 * markScale;
const apex = { x: center, y: center + (350 - center) * markScale };
const leftFoot = { x: center + (360 - center) * markScale, y: center + (650 - center) * markScale };
const rightFoot = { x: center + (664 - center) * markScale, y: center + (650 - center) * markScale };
const strokeWidth = 18 * markScale;
const nodes = [
  { x: center, y: center + (340 - center) * markScale, r: 82 * markScale },
  { x: center + (352 - center) * markScale, y: center + (650 - center) * markScale, r: 72 * markScale },
  { x: center + (672 - center) * markScale, y: center + (650 - center) * markScale, r: 72 * markScale },
];

/* 节点标的最小外接圆（圆心 Y / 半径）：前景层按它把图形收进 Android 安全区。
 * 顶点 = 顶部节点上缘，底点 = 脚部节点下缘，半宽 = 512 - 左节点左缘。 */
const markTop = nodes[0].y - nodes[0].r;
const markBottom = nodes[1].y + nodes[1].r;
const markHalfWidth = center - (nodes[1].x - nodes[1].r);
const markCenterY =
  (markHalfWidth ** 2 + markBottom ** 2 - markTop ** 2) / (2 * (markBottom - markTop));
const markRadius = markCenterY - markTop;

/** 节点标在设计坐标 (x, y) 处的覆盖率：[连线（90% 不透明）, 节点] */
function markCoverage(x, y) {
  const lineDistance = Math.min(
    segmentDistance(x, y, apex.x, apex.y, leftFoot.x, leftFoot.y),
    segmentDistance(x, y, apex.x, apex.y, rightFoot.x, rightFoot.y),
  );
  const nodeDistance = Math.min(...nodes.map((n) => Math.hypot(x - n.x, y - n.y) - n.r));
  return [coverage(lineDistance - strokeWidth) * 0.9, coverage(nodeDistance)];
}

/** 对角渐变（左上青 → 右下蓝），t ∈ [0, 1] */
function gradient(t) {
  return [mix(26, 55, t), mix(190, 108, t), mix(177, 235, t)];
}

/**
 * 渲染一张画布。
 *   tile       圆角渐变瓷砖 + 节点标（桌面 / 安装器图标）
 *   background 满版渐变（Android 自适应图标背景层）
 *   foreground 透明底 + 节点标，按 scale 缩放并把外接圆心对到画布中心
 *              （Android 自适应图标前景层 / 单色层）
 */
function render(kind, scale = 1) {
  const rows = [];
  for (let py = 0; py < size; py++) {
    const row = Buffer.alloc(1 + size * 4);
    for (let px = 0; px < size; px++) {
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      if (kind === 'tile') {
        const tileAlpha = coverage(roundedRectDistance(px, py, center, center, tileHalf, tileRadius));
        if (tileAlpha > 0) {
          [r, g, b] = gradient((px + py) / (size * 2));
          a = Math.round(tileAlpha * 255);
        }
      } else if (kind === 'background') {
        [r, g, b] = gradient((px + py) / (size * 2));
        a = 255;
      }
      const x = kind === 'foreground' ? center + (px - center) / scale : px;
      const y = kind === 'foreground' ? markCenterY + (py - center) / scale : py;
      const [lineAlpha, nodeAlpha] = markCoverage(x, y);
      if (kind === 'foreground') {
        a = Math.max(Math.round(lineAlpha * 255), Math.round(nodeAlpha * 255));
        r = g = b = 255;
      } else if (kind === 'tile') {
        if (lineAlpha > 0) {
          r = mix(r, 255, lineAlpha);
          g = mix(g, 255, lineAlpha);
          b = mix(b, 255, lineAlpha);
          a = Math.max(a, Math.round(lineAlpha * 255));
        }
        if (nodeAlpha > 0) {
          r = mix(r, 255, nodeAlpha);
          g = mix(g, 255, nodeAlpha);
          b = mix(b, 255, nodeAlpha);
          a = Math.max(a, Math.round(nodeAlpha * 255));
        }
      }
      const offset = 1 + px * 4;
      row[offset] = r;
      row[offset + 1] = g;
      row[offset + 2] = b;
      row[offset + 3] = a;
    }
    rows.push(row);
  }
  return Buffer.concat(rows);
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const name = Buffer.from(type);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(Buffer.concat([name, data])));
  return Buffer.concat([length, name, data, checksum]);
}
function encodePng(raw) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}
function write(name, kind, scale) {
  const file = path.join(output, name);
  fs.writeFileSync(file, encodePng(render(kind, scale)));
  console.log('Generated', path.relative(root, file));
}

/* Android 自适应图标：画布 108dp，启动器裁切后可见区 66dp，且外接圆直径 ≤ 66dp
 * 才保证任何遮罩形状下都不被切到。这里让外接圆占画布的 56%，四周留出视差余量。 */
const ANDROID_SAFE_ZONE = 0.56;
const foregroundScale = (ANDROID_SAFE_ZONE * size) / (2 * markRadius);

write('stellaris-icon.png', 'tile');
write('stellaris-icon-android-fg.png', 'foreground', foregroundScale);
write('stellaris-icon-android-bg.png', 'background');

const manifest = {
  default: 'stellaris-icon.png',
  android_fg: 'stellaris-icon-android-fg.png',
  android_bg: 'stellaris-icon-android-bg.png',
  android_monochrome: 'stellaris-icon-android-fg.png',
  // 只作用于旧版（API < 26）合成图标：前景按外接框缩放到图标的 52%，
  // 与自适应图标里节点标/可见区的比例保持一致
  android_fg_scale: 52,
  // 仅在未提供 android_bg 时用作自适应图标底色；取渐变中点色
  bg_color: '#2895CE',
};
const manifestFile = path.join(output, 'stellaris-icon.json');
fs.writeFileSync(manifestFile, JSON.stringify(manifest, null, 2) + '\n');
console.log('Generated', path.relative(root, manifestFile));
