# Stellaris (GPUI)

Stellaris 全端 GPUI 纯 Rust 重写版。

- 前端:GPUI 0.3.0,严格纯 Rust(桌面 + 移动共用代码)。
- 语言:全项目纯 Rust;Android VPN 需要时允许 Kotlin 作为唯一例外。
- 移动端:GPUI 移动支持尚不完整,暂不参与构建。
- 旧 Tauri/Svelte/JS 实现:完整保存在 `tauri` 分支,仅作视觉/功能参考,不参与构建。
- 编译/截图/像素校准:全部走 GitHub Actions,本机不部署构建环境。

验收标准:GUI 界面与功能与原版 100% 一致(像素级对齐)。
