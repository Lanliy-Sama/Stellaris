# Stellaris 移植规范（子代理必读）

> **当前主开发目标（2026-12-18 起）：全端（桌面 + 移动）统一迁移到 GPUI，严格纯 Rust；移动端因 GPUI 支持尚不完整暂不参与构建，待支持成熟后加入；Android VPN 需要时允许 Kotlin 作为唯一例外（见 §3b）。**
> 下文 §1/§2/§5 的 Tauri/Svelte 约定仅适用于“保留但不参与构建”的旧前端，作为视觉/功能参考，不再是构建目标。

本仓库原将 Flutter 应用 Stellaris 的前端 1:1 移植到 Tauri 3 + Svelte 5 + Vite + JS（旧实现，保留作参考）。
**唯一验收标准：GUI 界面和功能与原版 100% 一致，用户无法体感差异（像素级对齐）。**

## 1. 技术纪律（违反即返工）

- **只用 Svelte 5 runes 语法**：`$state` / `$derived` / `$effect` / `$props` / `$bindable`；事件用新语法 `onclick={...}`（**禁止** `on:click` 旧语法，混用会编译失败）。
- **禁止 TypeScript**（.svelte + .js），禁止引入新 npm 依赖。
- **`src` 目录不允许出现任何独立 JS / CSS 文件**：可复用模块一律写成带 `<script module>` 的 `.svelte` 文件（`GlassOptics.svelte`、`Material3.svelte`、`Platform.svelte`、`Api.svelte` 均如此）。全局样式内联在 `App.svelte` 的 `:global` 块里，**不要修改 app.css**。
- 颜色一律用 CSS 变量：`var(--md-primary)` 等 M3 令牌；Flutter 硬编码色用 `var(--flutter-green)` 等。半透明组合优先用已有的 `--md-primary-06` 等辅助变量。
- 所有用户可见文案：原版走 i18n 的用 `t('key')`；原版硬编码中文的**保持硬编码中文原样**。
- `1px = 1px`：Dart 里的 EdgeInsets/SizedBox 数值直接映射为 CSS padding/margin/gap（logical px）。
- **构建与验证一律走 GitHub Actions，不在本地部署构建环境**；本机 shell 无 git/gh CLI，GitHub 操作用 MCP 工具。

## 2. 目录与引用路径

```
src/
├── App.svelte                       # 应用外壳：全局 :global 样式（含自定义背景分层）
├── main.js
└── lib/
    ├── i18n/                        # t(key, params) / getLocale / setLocale
    ├── theme/Material3.svelte       # M3 色彩引擎 → --md-* 令牌
    ├── theme/GlassOptics.svelte     # 液态玻璃物理光学模型（纯函数，勿改数值）
    ├── components/common/LiquidGlass.svelte  # 液态玻璃引擎 + 角色表（唯一玻璃来源）
    ├── services/ServiceManager.svelte       # sm 单例：全部业务服务
    ├── services/RoomConnections.svelte      # 多房间连接（桌面多实例 / Android VPN）
    ├── db/                           # tauri-plugin-sql(sqlite) 持久层
    ├── rust/Api.svelte               # Rust/Mock API 封装
    └── utils/                        # Platform / network / display / roomShareCodec
```

## 3. 液态玻璃（LiquidGlass v7）—— 全应用统一材质

- 开关：个性化设置 `sm.appSettingsState.liquidGlass`（默认关）；调试参数 `?glass=1` 强制开启；主题 `?theme=dark|light`。
- **新增玻璃表面的唯一方式**：在 `LiquidGlass.svelte` 的 `ROLES` 角色表里加选择器，并指定材质（clear / regular / prominent / compact）。**禁止**在组件 `<style>` 里另写 `backdrop-filter: blur(...)` ——那会绕开光学模型造成视觉不统一。
- 光学叠层画在伪元素上（`::after`，被占用时自动 `::before` / 元素本体），组件自己的悬停/选中背景当作色调保留。
- 交互钩子（组件可用）：`.lg-glass` / `.lg-spec` / `.lg-dragging` 类；`--lg-x` / `--lg-y` 指针高光坐标；`--lg-press` 按压。
- 物理量（Snell 折射 / Fresnel / Beer–Lambert / GGX / Cauchy 色散）全部在 `GlassOptics.svelte`，材质参数（bevel / blur / veil / roughness）改这里，不要在别处复制数值。

## 3b. GPUI 桌面前端（src-gpui/，主开发目标）

- **用户决策（2026-12-18）**：全端（桌面 + 移动）全量移植到 GPUI；v1.0.4 搁置不发布；直接全量重写；编译+截图校准全走 GitHub Actions；同仓库 `src-gpui/` 新目录，共用 `astral-core`。
- **语言硬约束**：整个项目必须纯 Rust，不允许其他语言的依赖。**唯一例外**：Android VPN 实现若平台 API 必须 Kotlin，则 Android 端允许 Kotlin（其余仍严格纯 Rust）。边界：
  - **桌面端：严格纯 Rust**（界面 `src-gpui/` + 业务 `astral-core` + 数据层 Rust SQLite）。
  - **Android 端**：界面与业务仍为 Rust GPUI；VPN 若平台 API 必须 Kotlin，则 **允许 Kotlin 例外**（仅 VPN 实现层）。GPUI 移动端支持尚不完整，**暂不参与构建**。
  - **旧 Tauri/Svelte/JS 前端：保留但不参与构建**，仅作视觉/功能参考；CI 不再构建它们。
  - 数据层弃用 `tauri-plugin-sql`，改用 `rusqlite` 等纯 Rust SQLite。
- **液态玻璃 v7 优化已停止**：不再迭代液态玻璃效果。
- 工具链：`src-gpui/.cargo/config.toml` 与 Tauri 版同基线（nightly + Cranelift + `-Ctarget-cpu=x86-64-v4`），**不得修改**；GPUI / gpui_platform 均 `0.3.0`。
- 复用地基（保证像素对齐）：
  - 色彩：Rust crate `material-color-utilities`（与 Svelte 版同 HCT/CAM16 算法源），种子色默认 `#2196F3`，surfaceContainer tone 映射照抄 Material3.svelte。
  - 字体：直接 `include_bytes!` 复用 `public/fonts/MiSans-Regular.ttf` / `MiSans-Demibold.ttf`，与 Flutter/Tauri 同字形度量。
  - i18n：运行时读 `public/translations/{zh,en}.json`（170 键扁平），回退 zh。
  - 业务：`astral-core` 的 `api` 模块（18 个纯 Rust 函数）直接调用，无需经 Tauri IPC。
- GPUI 无内置截图 API：CI 用 Xvfb（GLX + lavapipe 软件渲染）+ ImageMagick `import -window root` 外部抓屏；`gpui.yml` 负责编译/截图/产物上传。黑屏必须靠像素直方图/窗口树诊断，CI 绿灯不代表渲染正确。
- 像素基准：`docs/specs/*.md`（源码核对版数值）+ `docs/screenshots/*.png`（Flutter 原版）。

## 4. 平台行为约定

- **Android / 移动端**：目标为纯 Rust GPUI，共用 `src-gpui/` 同一套代码；GPUI 移动端支持尚不完整，**暂不参与构建**。VPN 若必须 Kotlin 则按 §3b 例外处理（仅 VPN 实现层，其余纯 Rust）。待上游 GPUI 移动端支持成熟后加入 CI。
- **Linux**：`run()` 入口已禁用 WebKitGTK DMABUF；自启动走 XDG autostart；TUN 权限探测 `tun_capability_status` + 前端提示；构建验证靠 build.yml 的 xvfb 冒烟 + ui-preview.yml 截图。
- **指令集基线是用户明确要求**：`src-tauri/.cargo/config.toml` 的 target-cpu / +lse 配置**不得修改**。

## 5. 现成组件 API

- **Icon**：`<Icon name="person" size={22} color="var(--md-primary)" filled={false}/>`
- **Dialog / TextField / Switch / DropdownField / Progress / SubPage**：同原版形状，见组件文件头注释。
- **Snackbar**：`snackError / snackSuccess / snackInfo`（`snackbars.svelte` 模块）。
- 全局 CSS 类：`.md-card` `.md-list-tile` `.md-btn` 系 `.md-fab` `.md-switch` `.md-menu` `.md-text-field` `.md-dropdown` `.md-segmented` `.md-expansion` 排版类 `.md-title-medium` 等。

## 6. 视觉保真关键点

1. 字号/字重/间距/圆角逐值对照原 Dart 文件；MiSans 字重怪癖已在 CSS 注册层处理。
2. 布局断点（按 window.innerWidth）：首页网格 ≥1200→5列 / ≥900→4 / ≥600→3 / 其余 2；房间 4/3/2/1；用户 3/2/1。
3. IndexedStack 保活已由 MainScreen 处理；页面根 `height:100%; overflow-y:auto`。
4. FAB 右下 `position:absolute; right:16px; bottom:16px`。
5. 空状态 / 加载 / 错误态 / hover 都要对照原版。

## 7. 交付要求

- 只创建/修改分配的文件；写完自查：导入路径、runes 语法、无 TS、无未定义变量。
- 报告：创建的文件、保真决策、存疑点。
