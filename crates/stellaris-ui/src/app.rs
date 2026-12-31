//! 应用根视图：持有共享状态仓 + 当前主题，驱动 Shell 渲染。
//!
//! 上游用 `signals` + `get_it` 做响应式；GPUI 侧用 `stellaris_core::Store`
//! （带版本号的快照仓）+ `Context::notify` 触发重绘，语义等价。

use crate::shell::{Shell, ShellEvent};
use gpui::{
    AppContext as _, BorrowAppContext as _, Context, Entity, IntoElement, ParentElement, Render,
    Styled, Window,
};
use stellaris_core::{AppState, SharedStore, Store};

/// GPUI 全局：当前共享状态仓（运行期与 CI 截图共用同一入口）。
pub struct GlobalStore(pub SharedStore);
impl gpui::Global for GlobalStore {}

pub struct AppEntities {
    pub shell: Entity<Shell>,
}

/// 有状态根视图。
pub struct StellarisApp {
    store: SharedStore,
    shell: Entity<Shell>,
}

impl StellarisApp {
    /// 用指定初始状态构造（CI 截图用它注入样例数据 / 指定 Tab）。
    pub fn new(initial: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = std::sync::Arc::new(Store::new(initial));
        cx.set_global(GlobalStore(store.clone()));
        let shell = cx.new(|cx| Shell::new(store.clone(), window, cx));
        cx.subscribe(&shell, |this, _shell, event: &ShellEvent, cx| {
            // 壳层变更（切 Tab/改主题）时刷新根视图。
            let _ = this;
            let _ = event;
            cx.notify();
        })
        .detach();
        Self { store, shell }
    }

    /// 当前状态仓。
    pub fn store(&self) -> &SharedStore {
        &self.store
    }

    /// 给 capture 用的渲染入口（返回 Shell 实体）。
    pub fn shell_entity(&self) -> Entity<Shell> {
        self.shell.clone()
    }
}

impl Render for StellarisApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div().size_full().child(self.shell.clone())
    }
}
