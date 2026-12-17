# Stellaris GPUI 重写规范（纯 Rust）

> 本分支（`main`）是 Stellaris 的**全量重写版**：全端（桌面 + 移动）统一使用 GPUI，严格纯 Rust。
> 旧的 Tauri 3 + Svelte 5 + Vite + JS 实现**完整保留在 `tauri` 分支**，仅作视觉/功能参考，**不参与构建**。
> **唯一验收标准：GUI 界面和功能与 Flutter 原版 100% 一致（像素级对齐）。**

## 1. 技术纪律（违反即返工）

- **全项目纯 Rust**，不允许其他语言的依赖。**唯一例外**：Android VPN 实现若平台 API 必须 Kotlin，则允许 Kotlin（仅 Android 端 VPN 实现层）。禁止 JS/TS/Dart/Go 等进入构建。
- **工具链基线（用户明确要求，不得修改）**：nightly + Cranelift + `-Ctarget-cpu=x86-64-v4`（GPUI 与旧 Tauri 同基线）。Android aarch64 的 `+lse` 基线同样不得修改。
- **移动端**：界面与业务共用桌面同一套 GPUI Rust 代码；GPUI 移动支持尚不完整，**暂不参与构建/验证**，待上游成熟后加入。Android VPN 的 Kotlin 实现层为唯一例外。
- **构建与验证一律走 GitHub Actions，不在本地部署构建环境**；本机 shell 无 git/gh CLI，GitHub 操作用 MCP 工具。
- **液态玻璃 v7 优化已停止**，不再迭代；v1.0.4 搁置不发布。

## 2. 目录结构

```
.
├── Cargo.toml                 # workspace: UI + core + db
├── .cargo/config.toml         # 不可修改的 CPU/Cranelift 基线
├── crates/
│   ├── stellaris-ui/          # GPUI 0.3.0 桌面/移动共用界面
│   ├── stellaris-core/        # 纯 Rust 业务（自 tauri 分支 astral-core 迁入，无 Tauri IPC）
│   └── stellaris-db/          # rusqlite 持久层（替代 tauri-plugin-sql）
├── docs/
│   ├── specs/*.md             # 像素基准（源码核对版数值）
│   └── screenshots/*.png      # Flutter 原版截图基准
├── public/
│   ├── fonts/                 # MiSans-Regular/Demibold.ttf（include_bytes! 复用）
│   ├── translations/          # zh.json / en.json
│   └── icons/
└── .github/workflows/         # GPUI 编译 + 截图 + 像素校准（唯一验证途径）
```

## 3. 像素对齐基准（已迁入 main，直接使用）

- `docs/specs/{home,rooms,settings,magicwall,servers-nat-tools}.md`：从 Flutter 源码核对的数值，逐值实现。
- `docs/screenshots/*.png`（27 张）：Flutter 原版截图，作为差分基准。当前模型不支持图片输入，视觉验证靠 CI 像素采样/差分。
- 字体：`public/fonts/MiSans-Regular.ttf` / `MiSans-Demibold.ttf`，`include_bytes!` 直接嵌入，保证字形度量一致；图标字体 `material-symbols-outlined.woff2`。
- i18n：`public/translations/{zh,en}.json`，**364 个叶子键，完全扁平**（旧文档写的 170 键已过时）。插值规则 `t(key, params)` 用 `\{k\}` 全局替换；缺失回退 zh；再缺失返回 key。18 条值含占位符。原版硬编码中文保持原样（见各 spec 的「硬编码中文清单」）。
- 色彩引擎：`material-color-utilities`（Rust，`themeFromSourceColor` + 官方 tone 映射），与 Flutter `ColorScheme.fromSeed` 同源。
  - 默认种子色 `#2196F3`（Colors.blue）。**首次建库实际写入 `0xFFFF5722` → `#FF5722`**（ThemeSettings 构造默认，见 ServiceManager.svelte:363）；运行时若读到 `#2196F3` 则按显示默认处理。
  - surfaceContainer tone 映射（与 Flutter 一致）：
    - light：lowest=100, low=96, container=94, high=92, highest=90, dim=87, bright=98
    - dark：lowest=4, low=10, container=12, high=17, highest=21, dim=6, bright=24
- 更新下载镜像：**只允许 `gh-proxy.org`** 作为 GitHub 加速镜像（xmly / ghfast 已移除，见 [[update mirrors]] 决策）；注意 `docs/specs/home.md` 为历史基线，仍列旧镜像，实现时以本规则为准。

## 4. 业务与数据层

- 业务：直接复用纯 Rust `astral-core` 的 `api` 模块（无 Tauri IPC、无 WebKit、无 JS）。可直接复用的纯业务函数约 21 个（easytier_version / get_running_info / get_network_status / create_server / close_server / firewall / interface metric / magic_wall 等），系统副作用类 6 个（tcp_ping / has_npcap_driver / tun_capability_status / optimize_memory / set_startup / frontend_log）按需包装。Tauri/IPC 窗口类函数（remote_desktop_input / open_watch_window / set_desktop_lyrics_* / open_external / vpn_prepare / vpn_start / vpn_stop）需在 GPUI 下重新设计或舍弃。
- 数据：弃用 `tauri-plugin-sql`，改用 `rusqlite`。复刻 10 张表，结构统一为 `(id INTEGER PRIMARY KEY, data TEXT NOT NULL)`：
  `rooms`, `servers`, `all_settings`, `net_config`, `theme_settings`, `mw_rules`, `mw_groups`, `mw_events`, `app_assets`, `bgm_playlist`。
  CRUD 仅 5 类 SQL：`CREATE TABLE IF NOT EXISTS` / `SELECT id, data FROM <t>` / `INSERT INTO <t> (data) VALUES ($1)` / `INSERT OR REPLACE INTO <t> (id,data) VALUES ($1,$2)` / `DELETE FROM <t> [WHERE id=$1]`。落盘 `<data_root>/astral.db`，`data_root` 为安装目录 `/data`。

## 5. 无头截图与像素校准

- GPUI 无内置截图 API：CI 用 Xvfb（GLX + lavapipe 软件 Vulkan）+ ImageMagick 抓屏。
- **已知问题**：上一阶段锚点渲染管线正常（`render` 被调用、窗口存在），但 root 截图全黑，根因是抓屏方式读不到 wgpu GPU surface。修复方向：强制 wgpu GL 软件后端（lavapipe）、抓具体 GPUI 窗口而非 root、像素直方图断言非单色。CI 绿灯 ≠ 渲染正确，必须做像素统计。
- 每页实现后以 spec 数值 + 截图差分为验收，逐页一个里程碑。

## 6. 交付要求

- 只创建/修改分配的文件；写完自查：模块路径、无未定义符号、无其他语言依赖。
- 报告：创建的文件、保真决策、存疑点。
