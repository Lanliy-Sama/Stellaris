//! 主壳（上游 `Shell`）：侧栏 / 顶栏 / 四 Tab / 液体导航动画驱动。
//!
//! 本地端口保留上游的导航与视觉结构：
//! - 宽屏（≥600）显示 92px 悬浮侧栏 + 44px 桌面标题栏；
//! - 窄屏（<600）显示底部悬浮胶囊；
//! - 四个固定页签：联机 / 服务器 / 收藏 / 设置；
//! - 选中 Tab 时用 `LiquidNav` 弹簧动画驱动指示器（`request_animation_frame`
//!   驱动 60fps 帧步进），并渲染对应页面。

use crate::liquid::LiquidNav;
use crate::pages;
use crate::routing::{Overlay, Route, RouteStack};
use crate::theme::{self, dims, Palette};
use crate::widgets::nav::{bottom_nav, default_items, left_nav, NavItem};
use crate::widgets::titlebar::{DesktopTitleBar, TitleBarCenter};
use gpui::{
    div, px, App, Context, Div, ElementId, Entity, IntoElement, ParentElement, Render,
    SharedString, Stateful, Styled, Window,
};
use std::time::{Duration, Instant};
use stellaris_core::{SharedStore, Store, ThemeId};

/// 壳层对外事件。
#[derive(Debug, Clone)]
pub enum ShellEvent {
    TabChanged(usize),
    ThemeChanged(ThemeId),
}

impl gpui::EventEmitter<ShellEvent> for Shell {}

/// 页签枚举（与固定槽位顺序一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard = 0,
    Servers = 1,
    Bookmarks = 2,
    Settings = 3,
}

impl Tab {
    pub fn from_index(i: usize) -> Self {
        match i {
            1 => Tab::Servers,
            2 => Tab::Bookmarks,
            3 => Tab::Settings,
            _ => Tab::Dashboard,
        }
    }
}

/// 主壳状态。
pub struct Shell {
    store: SharedStore,
    items: Vec<NavItem>,
    selected: usize,
    nav: LiquidNav,
    last_tick: Instant,
    width: f32,
    height: f32,
    /// 图表脉冲相位（0..1，1.5s 周期；测速页曲线头部使用）。
    pulse: f32,
    /// 节日粒子相位（0..1，10s 循环；首页风景卡与祝福卡片使用）。
    festival_progress: f32,
    /// 弹窗输入框的焦点句柄 / 聚焦态 / 输入缓冲（上游各弹窗的 `TextEditingController`）。
    dialog_focus: gpui::FocusHandle,
    dialog_focused: bool,
    dialog_text: String,
    /// 当前轻提示（同一时间只显示一条，后到的立即替换前一条）。
    toast: Option<ToastState>,
    /// 「已从收藏移除」的撤销暂存（上游 Toast actionLabel=撤销 → upsertBookmark）。
    pending_undo: Option<stellaris_core::Bookmark>,
    /// 当前页签进入时刻（`FadeInSection` 入场时间轴起点；上游切 Tab 即重建页并播放）。
    page_entered: Instant,
    /// 主题切换过渡（水滴揭示）：Old → New，进度 0..1。
    pub theme_transition: Option<ThemeTransition>,
    /// 当前浮层（弹窗 / 底部弹层）；`Overlay::None` 表示无弹窗。
    pub overlay: Overlay,
    /// 二级页路由栈（测速 / 关于 / VPN 路由）。
    pub routes: RouteStack,
}

/// 轻提示（上游 `app_toast.dart` 的 `_ToastView` 状态）。
#[derive(Debug, Clone, PartialEq)]
pub struct ToastState {
    pub message: String,
    pub action_label: Option<String>,
    /// 自显示以来的秒数。
    pub elapsed: f32,
    /// 停留时长（默认 2.2s，到达后开始退场）。
    pub duration: f32,
    /// 退场已进行的秒数（None 表示未退场）。
    pub dismissing_for: Option<f32>,
}

/// 上游默认停留时长（秒）。
pub const TOAST_DURATION: f32 = 2.2;

impl ToastState {
    /// 可见度 0..1：入场 `motionBase = 200ms` easeOutCubic；退场 200ms easeInCubic 反向。
    fn visibility(&self) -> f32 {
        let base = dims::MOTION_BASE.as_secs_f32();
        match self.dismissing_for {
            Some(s) => 1.0 - ease_in_cubic((s / base).clamp(0.0, 1.0)),
            None => ease_out_cubic((self.elapsed / base).clamp(0.0, 1.0)),
        }
    }

    /// 推进一帧；返回是否仍需动画。
    fn step(&mut self, dt: f32) -> bool {
        if let Some(s) = &mut self.dismissing_for {
            *s += dt;
            return *s < dims::MOTION_BASE.as_secs_f32();
        }
        self.elapsed += dt;
        if self.elapsed >= self.duration {
            self.dismissing_for = Some(0.0);
        }
        true
    }
}

/// 主题水滴揭示状态（上游 `ThemeWaterDropHost`）。
#[derive(Debug, Clone, Copy)]
pub struct ThemeTransition {
    pub from: ThemeId,
    pub to: ThemeId,
    pub elapsed: Duration,
    pub duration: Duration,
    pub origin: (f32, f32),
}

impl Shell {
    pub fn new(store: SharedStore, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let initial_tab = Self::capture_tab_from_env();
        let items = default_items();
        let nav = LiquidNav::new(items.len(), initial_tab);
        let mut shell = Self {
            store,
            items,
            selected: initial_tab,
            nav,
            last_tick: Instant::now(),
            width: crate::WINDOW_WIDTH_HINT,
            height: crate::WINDOW_HEIGHT_HINT,
            pulse: 0.0,
            festival_progress: 0.0,
            dialog_focus: cx.focus_handle(),
            dialog_focused: false,
            dialog_text: String::new(),
            toast: None,
            pending_undo: None,
            // 无头截图（`GPUI_CAPTURE_PATH` 存在）下跳过入场动画，保证像素断言稳定。
            page_entered: if std::env::var("GPUI_CAPTURE_PATH").is_ok() {
                Instant::now() - Duration::from_secs(10)
            } else {
                Instant::now()
            },
            theme_transition: None,
            overlay: Overlay::None,
            routes: RouteStack::new(),
        };
        shell.nav.reduce_motion = cx.reduce_motion();
        shell
    }

    /// CI 截图用：`STELLARIS_TAB` 指定初始页签（dashboard / servers / bookmarks / settings）。
    fn capture_tab_from_env() -> usize {
        match std::env::var("STELLARIS_TAB").ok().as_deref() {
            Some("servers") => Tab::Servers as usize,
            Some("bookmarks") | Some("favorites") => Tab::Bookmarks as usize,
            Some("settings") => Tab::Settings as usize,
            _ => Tab::Dashboard as usize,
        }
    }

    /// 当前页签。
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// 当前主题（来自状态仓）。
    pub fn palette(&self) -> Palette {
        Palette::of(self.store.snapshot().theme_id())
    }

    /// 当前主题 id。
    pub fn palette_theme(&self) -> ThemeId {
        self.store.snapshot().theme_id()
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let index = index.min(self.items.len().saturating_sub(1));
        if index == self.selected {
            // 重复点击当前 Tab：交回页面自行处理（滚动回顶等）。
            cx.emit(ShellEvent::TabChanged(index));
            return;
        }
        self.selected = index;
        self.nav.update_selection(index);
        self.nav.animating = true;
        self.page_entered = Instant::now();
        self.last_tick = Instant::now();
        cx.notify();
        cx.emit(ShellEvent::TabChanged(index));
    }

    fn press(&mut self, index: usize, pressed: bool, cx: &mut Context<Self>) {
        self.nav.set_pressed(index, pressed);
        self.last_tick = Instant::now();
        cx.notify();
    }

    /// 推进液体导航弹簧一帧；仍需动画时请求下一帧。
    pub fn step_animation(&mut self, cx: &mut Context<Self>, window: &mut Window) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        let still = self.nav.step(dt);
        if let Some(t) = &mut self.theme_transition {
            t.elapsed += Duration::from_secs_f32(dt);
            if t.elapsed >= t.duration {
                self.theme_transition = None;
            }
        }
        if still || self.theme_transition.is_some() {
            window.request_animation_frame();
        }
        cx.notify();
    }

    /// 切换主题并启动水滴揭示动画（上游 `ThemeRevealController.beginReveal`）。
    pub fn begin_theme_reveal(
        &mut self,
        from: ThemeId,
        to: ThemeId,
        origin: (f32, f32),
        cx: &mut Context<Self>,
    ) {
        let reduce = cx.reduce_motion();
        self.store.set_theme(to);
        if reduce {
            self.theme_transition = None;
        } else {
            self.theme_transition = Some(ThemeTransition {
                from,
                to,
                elapsed: Duration::ZERO,
                duration: dims::MOTION_REVEAL,
                origin,
            });
            self.last_tick = Instant::now();
        }
        cx.notify();
        cx.emit(ShellEvent::ThemeChanged(to));
    }

    /// 当前浮层（只读）。
    pub fn overlay(&self) -> &Overlay {
        &self.overlay
    }

    /// 打开一个浮层（上游 `showDialog`）。带输入框的弹窗按规格预填输入缓冲并自动聚焦。
    pub fn open_overlay(&mut self, overlay: Overlay, cx: &mut Context<Self>) {
        self.dialog_text = match &overlay {
            Overlay::BookmarkName(spec) => spec.initial_name.clone(),
            Overlay::BookmarkEdit(spec) => spec.bookmark.custom_name.clone(),
            Overlay::EditProfile(spec) => spec.name.clone(),
            Overlay::JoinRoom(spec) => spec.code.clone(),
            Overlay::VirtualIp(spec) => spec.value.clone(),
            Overlay::VpnRouteEdit(spec) => spec.value.clone(),
            Overlay::CreateRoom(spec) => spec.query.clone(),
            Overlay::SpeedNodePicker(spec) => spec.query.clone(),
            _ => String::new(),
        };
        self.dialog_focused = matches!(
            overlay,
            Overlay::BookmarkName(_)
                | Overlay::BookmarkEdit(_)
                | Overlay::EditProfile(_)
                | Overlay::JoinRoom(_)
                | Overlay::VirtualIp(_)
                | Overlay::VpnRouteEdit(_)
        );
        self.overlay = overlay;
        cx.notify();
    }

    /// 关闭当前浮层（等价 `Navigator.pop`）。
    pub fn close_overlay(&mut self, cx: &mut Context<Self>) {
        if self.overlay != Overlay::None {
            self.overlay = Overlay::None;
            self.dialog_focused = false;
            cx.notify();
        }
    }

    /// 轻提示（上游 `showAppToast`）：同一时间只显示一条，默认停留 2.2s；
    /// `action_label` 提供时右侧显示操作文字（如「撤销」）。
    pub fn show_toast(
        &mut self,
        message: impl Into<String>,
        action_label: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        self.toast = Some(ToastState {
            message: message.into(),
            action_label: action_label.map(|s| s.to_string()),
            elapsed: 0.0,
            duration: TOAST_DURATION,
            dismissing_for: None,
        });
        self.last_tick = Instant::now();
        cx.notify();
    }

    /// 立即开始退场当前轻提示。
    pub fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        if let Some(t) = &mut self.toast {
            if t.dismissing_for.is_none() {
                t.dismissing_for = Some(0.0);
            }
        }
        cx.notify();
    }

    /// 推入二级页（上游 `Navigator.push(astralPageRoute(...))`）。
    pub fn push_route(&mut self, route: crate::routing::Route, cx: &mut Context<Self>) {
        self.routes.push(route);
        self.last_tick = Instant::now();
        cx.notify();
    }

    /// 返回上一级（上游 `Navigator.pop`）。
    pub fn pop_route(&mut self, cx: &mut Context<Self>) {
        self.routes.pop();
        self.last_tick = Instant::now();
        cx.notify();
    }

    /// 渲染当前二级页（按 `Route` 分发；回调经 `Shell` 实体回写到状态仓 / Overlay）。
    fn render_route(
        &self,
        route: &Route,
        snapshot: &stellaris_core::AppState,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let entity = cx.entity();
        let on_back: Box<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)> = Box::new(
            move |_ev, _w, cx| {
                entity.update(cx, |this, cx| this.pop_route(cx));
            },
        );
        let speed_pulse = self.pulse;
        let width = self.width;
        let height = self.height;
        match route {
            Route::About => {
                let e_issues = cx.entity();
                let e_dl = cx.entity();
                let e_check = cx.entity();
                crate::pages::about::render(
                    snapshot,
                    palette,
                    on_back,
                    Box::new(move |_ev, _w, cx| {
                        e_check.update(cx, |_this, cx| {
                            cx.open_url(stellaris_core::GITHUB_RELEASES_API_URL);
                        })
                    }),
                    Box::new(move |_ev, _w, cx| {
                        e_dl.update(cx, |_this, cx| {
                            cx.open_url(stellaris_core::GITHUB_RELEASES_PAGE);
                        })
                    }),
                    Box::new(move |_ev, _w, cx| {
                        e_issues.update(cx, |_this, cx| {
                            cx.open_url(stellaris_core::GITHUB_ISSUES_PAGE);
                        })
                    }),
                )
            }
            Route::SpeedTest => {
                let e_refresh = cx.entity();
                let e_pick = cx.entity();
                let e_start = cx.entity();
                crate::pages::speed_test::render(
                    snapshot,
                    palette,
                    width,
                    height,
                    speed_pulse,
                    on_back,
                    std::rc::Rc::new(move |w, cx| {
                        e_refresh.update(cx, |this, cx| this.speed_test_refresh(w, cx));
                    }),
                    std::rc::Rc::new(move |w, cx| {
                        e_pick.update(cx, |this, cx| this.speed_test_pick_node(w, cx));
                    }),
                    std::rc::Rc::new(move |w, cx| {
                        e_start.update(cx, |this, cx| this.speed_test_start(w, cx));
                    }),
                )
            }
            Route::VpnRoutes => {
                let e_add = cx.entity();
                let e_edit = cx.entity();
                let e_del = cx.entity();
                crate::pages::vpn_routes::render(
                    snapshot,
                    palette,
                    on_back,
                    std::rc::Rc::new(move |w, cx| {
                        e_add.update(cx, |this, cx| this.vpn_route_add(w, cx));
                    }),
                    std::rc::Rc::new(move |i, w, cx| {
                        e_edit.update(cx, |this, cx| this.vpn_route_edit(i, w, cx));
                    }),
                    std::rc::Rc::new(move |i, w, cx| {
                        e_del.update(cx, |this, cx| this.vpn_route_delete(i, w, cx));
                    }),
                )
            }
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 宽度取窗口视口。
        let viewport = window.viewport_size();
        self.width = viewport.width.as_f32();
        self.height = viewport.height.as_f32();
        let is_compact = self.width < theme::BREAKPOINT_NARROW;
        let palette = self.palette();
        let snapshot = self.store.snapshot();

        // 视图构建前推进动画（避免在 draw 中再触发重绘循环）。
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        let mut routes_animating = false;
        if self.nav.animating || self.theme_transition.is_some() || !self.routes.is_empty() {
            let still = self.nav.step(dt);
            if let Some(t) = &mut self.theme_transition {
                t.elapsed += Duration::from_secs_f32(dt);
                if t.elapsed >= t.duration {
                    self.theme_transition = None;
                }
            }
            if !self.routes.is_empty() {
                routes_animating = self.routes.step(Duration::from_secs_f32(dt));
            }
            if still || self.theme_transition.is_some() || routes_animating {
                window.request_animation_frame();
            }
        }
        // 测速页曲线头部脉冲：1.5s 循环，仅在测速进行中推进。
        let speed_test_running = self
            .routes
            .top()
            .map(|e| e.route == crate::routing::Route::SpeedTest && snapshot.speed_test.running)
            .unwrap_or(false);
        if speed_test_running {
            self.pulse = (self.pulse + dt / 1.5) % 1.0;
            window.request_animation_frame();
        } else {
            self.pulse = 0.0;
        }
        // 节日粒子：10s 循环，仅在首页风景卡或祝福卡片可见时推进。
        let festival_visible = snapshot.today_festival().is_some()
            && (self.selected == Tab::Dashboard as usize
                || matches!(self.overlay, Overlay::FestivalCard(_)));
        if festival_visible && !cx.reduce_motion() {
            self.festival_progress = (self.festival_progress + dt / crate::widgets::festival::CYCLE_SECS) % 1.0;
            window.request_animation_frame();
        }
        let festival_progress = self.festival_progress;
        // 轻提示：入场 200ms / 停留 2.2s / 退场 200ms。
        if let Some(t) = &mut self.toast {
            if !t.step(dt) {
                self.toast = None;
            } else {
                window.request_animation_frame();
            }
        }
        let toast_view = self.toast.as_ref().map(|t| (t.visibility(), t.message.clone(), t.action_label.clone()));

        // 背景：窄屏 canvas、宽屏 background（上游 shell.dart 的 backgroundColor）。
        let page_bg = if is_compact {
            palette.canvas
        } else {
            palette.background
        };
        let content_bg = palette.background;

        // 当前页内容（`FadeInSection` 入场时间轴：最大 order 4 → 60×4 + 260 = 500ms）。
        let page_age = if cx.reduce_motion() { f32::MAX } else { self.page_entered.elapsed().as_secs_f32() };
        let page_ctx = pages::PageCtx {
            festival_progress,
            page_age,
        };
        if page_ctx.fade_in_animating(4) {
            window.request_animation_frame();
        }
        let page: Div = pages::render_page(self.selected, &snapshot, &palette, self.width, &page_ctx, cx);

        // 桌面顶栏
        let titlebar = if !is_compact {
            let center = if self.selected == Tab::Bookmarks as usize {
                TitleBarCenter::BookmarkSearch
            } else {
                TitleBarCenter::None
            };
            let bar = DesktopTitleBar {
                is_maximized: false,
                center,
                on_close: Box::new(|window, _cx| window.remove_window()),
                on_minimize: Box::new(|window, _cx| window.minimize_window()),
                on_toggle_maximize: Box::new(|window, _cx| window.zoom_window()),
            };
            Some(bar.render(&palette))
        } else {
            None
        };

        // 中央列：顶栏 + 内容
        let mut main_col = div().flex().flex_col().size_full();
        if let Some(bar) = titlebar {
            main_col = main_col.child(bar);
        }
        main_col = main_col.child(
            div()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .bg(content_bg)
                .overflow_hidden()
                .child(page),
        );

        let mut root = div().relative().size_full().bg(page_bg);

        if is_compact {
            // 窄屏：内容占满 + 底部悬浮胶囊。
            root = root
                .child(main_col)
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .right(px(0.0))
                        .bottom(px(0.0))
                        .child(bottom_nav(
                            &palette,
                            &self.items,
                            &self.nav,
                            snapshot.is_connected(),
                            self.width,
                            None,
                            {
                                let entity = cx.entity();
                                move |index, _window, cx| {
                                    entity.update(cx, |this, cx| this.select(index, cx));
                                }
                            },
                            {
                                let entity = cx.entity();
                                move |index, pressed, _window, cx| {
                                    entity.update(cx, |this, cx| this.press(index, pressed, cx));
                                }
                            },
                        )),
                );
        } else {
            // 宽屏：左侧占位 92 + 主列；侧栏浮在上层。
            let side_nav = left_nav(
                &palette,
                &self.items,
                &self.nav,
                snapshot.is_connected(),
                snapshot.avatar_seed,
                &snapshot.username,
                {
                    let entity = cx.entity();
                    move |index, _window, cx| {
                        entity.update(cx, |this, cx| this.select(index, cx));
                    }
                },
                {
                    let entity = cx.entity();
                    move |index, pressed, _window, cx| {
                        entity.update(cx, |this, cx| this.press(index, pressed, cx));
                    }
                },
            );
            root = root
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .size_full()
                        .child(div().w(px(dims::SIDE_NAV_WIDTH)).h_full())
                        .child(div().flex_1().min_w(px(0.0)).h_full().child(main_col)),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(0.0))
                        .left(px(0.0))
                        .bottom(px(0.0))
                        .w(px(dims::SIDE_NAV_WIDTH))
                        .child(side_nav),
                );
        }

        // 二级页（上游 `Navigator.push(astralPageRoute(...))`）：整窗覆盖，淡入 + 3% 上移。
        if let Some(entry) = self.routes.top().cloned() {
            let opacity = RouteStack::opacity_of(&entry);
            let slide = RouteStack::offset_frac_of(&entry) * self.height;
            let page = self.render_route(&entry.route, &snapshot, &palette, cx);
            root = root.child(
                div()
                    .absolute()
                    .top(px(slide))
                    .left(px(0.0))
                    .w_full()
                    .h(px(self.height))
                    .opacity(opacity)
                    .child(page),
            );
        }

        // 主题切换水滴揭示遮罩（旧主题以“反圆形裁剪”从点击处向外扩散消失）。
        if let Some(transition) = self.theme_transition {
            let from_palette = Palette::of(transition.from);
            let t = (transition.elapsed.as_secs_f32() / transition.duration.as_secs_f32()).clamp(0.0, 1.0);
            let eased = ease_out_cubic(t);
            // 覆盖全屏的旧主题色，挖出以 origin 为圆心的洞。
            let overlay = crate::widgets::dialogs::water_drop_overlay(
                &from_palette,
                transition.origin,
                eased,
                (self.width, crate::WINDOW_HEIGHT_HINT),
            );
            root = root.child(overlay);
        }

        // 弹窗层：在页面与导航之上叠加。
        if self.overlay != Overlay::None {
            let on_close: crate::widgets::overlays::OverlayAction = {
                let entity = cx.entity();
                std::rc::Rc::new(move |_action: Option<&str>, _window: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| this.close_overlay(cx));
                })
            };
            let on_action: std::rc::Rc<dyn Fn(&str, &mut Window, &mut App)> = {
                let entity = cx.entity();
                std::rc::Rc::new(move |action: &str, _window: &mut Window, cx: &mut App| {
                    entity.update(cx, |this, cx| {
                        this.handle_overlay_action(action, cx);
                    });
                })
            };
            let on_key: crate::widgets::overlays::KeyAction = {
                let entity = cx.entity();
                std::rc::Rc::new(
                    move |kind: &str, ch: Option<char>, _window: &mut Window, cx: &mut App| {
                        entity.update(cx, |this, cx| {
                            this.handle_dialog_key(kind, ch, cx);
                        });
                    },
                )
            };
            let selected_endpoint = snapshot
                .speed_test
                .selected
                .as_ref()
                .map(|n| n.endpoint())
                .unwrap_or_default();
            let focus = self.dialog_focus.clone();
            let ctx_ov = crate::widgets::overlays::OverlayCtx {
                palette: &palette,
                window_width: self.width,
                window_height: self.height,
                text: &self.dialog_text,
                focus: &focus,
                focused: self.dialog_focused,
                on_close,
                on_action,
                on_key,
                festival_progress,
            };
            if let Some(dialog) = crate::widgets::overlays::render_overlay(
                &ctx_ov,
                &self.overlay,
                &snapshot.bookmarks,
                &snapshot.speed_test.nodes,
                &selected_endpoint,
            ) {
                root = root.child(dialog);
            }
        }

        // 轻提示（上游根 Overlay 之上）：左右 20，底部 = padding.bottom + (窄屏 96 / 宽屏 28)，
        // 淡入 + 自身高度 30% 的上滑，最大宽 460，玻璃胶囊。
        if let Some((visibility, message, action_label)) = toast_view {
            let bottom = if is_compact { 96.0 } else { 28.0 };
            let mut row = div().flex().flex_row().items_center().child(
                div()
                    .font_family(crate::util::ui_font_family())
                    .text_size(px(14.0))
                    .font_weight(crate::util::W500)
                    .text_color(palette.text_primary)
                    .line_height(px(14.0 * 1.35))
                    .text_center()
                    .child(SharedString::from(message)),
            );
            if let Some(label) = action_label {
                let action_entity = cx.entity();
                row = row
                    .child(div().w(px(dims::SPACE12)))
                    .child(
                        div()
                            .px(px(dims::SPACE4))
                            .py(px(dims::SPACE2))
                            .id("toast-action")
                            .cursor_pointer()
                            .on_click(move |ev: &gpui::ClickEvent, _w, cx| {
                                cx.stop_propagation();
                                let _ = ev;
                                action_entity.update(cx, |this, cx| {
                                    this.handle_overlay_action("toast_action", cx)
                                });
                            })
                            .child(
                                div()
                                    .font_family(crate::util::ui_font_family())
                                    .text_size(px(14.0))
                                    .font_weight(crate::util::W600)
                                    .text_color(palette.accent)
                                    .child(SharedString::from(label)),
                            ),
                    );
            }
            let dismiss_entity = cx.entity();
            let capsule = crate::widgets::glass::glass_capsule(palette, dims::RADIUS_PILL, |b| {
                b.child(
                    div()
                        .px(px(dims::SPACE20))
                        .py(px(dims::SPACE12))
                        .id("toast")
                        .cursor_pointer()
                        .on_click(move |_ev, _w, cx| {
                            dismiss_entity.update(cx, |this, cx| this.dismiss_toast(cx));
                        })
                        .child(row),
                )
            });
            // 自身高度 30% 的位移以 `visibility` 反向换算：用近似高度 44 估算。
            let slide = (1.0 - visibility) * 44.0 * 0.3;
            root = root.child(
                div()
                    .absolute()
                    .left(px(dims::SPACE20))
                    .right(px(dims::SPACE20))
                    .bottom(px(bottom))
                    .flex()
                    .justify_center()
                    .opacity(visibility)
                    .child(div().max_w(px(460.0)).relative().top(px(slide)).child(capsule)),
            );
        }

        root
    }
}

impl Shell {
    /// 测速页：刷新节点表（上游 `loadNodes(forceRefresh: true)`）。本端口无远程节点源，
    /// 走上游失败分支：`error` 置为服务不可用文案（UI 显示 `ErrorState`）。
    fn speed_test_refresh(&mut self, _w: &mut Window, cx: &mut Context<Self>) {
        self.store.mutate_speed_test(|st| {
            st.loading = false;
            st.error = Some("测速节点服务暂不可用".to_string());
        });
        cx.notify();
    }

    /// 测速页：更换节点（上游 `showModalBottomSheet(_NodePickerSheet)`）。
    fn speed_test_pick_node(&mut self, _w: &mut Window, cx: &mut Context<Self>) {
        self.open_overlay(
            Overlay::SpeedNodePicker(crate::routing::SpeedNodePickerSpec::default()),
            cx,
        );
    }

    /// 首页「创建」：打开建房弹窗（上游 `showCreateRoomDialog(catalog: GameCatalog.pickerItems)`）。
    pub fn open_create_room(&mut self, cx: &mut Context<Self>) {
        let catalog: Vec<stellaris_core::GameCatalogEntry> =
            stellaris_core::picker_items(&stellaris_core::bundled_catalog())
                .into_iter()
                .cloned()
                .collect();
        self.open_overlay(
            Overlay::CreateRoom(crate::routing::CreateRoomSpec {
                catalog,
                query: String::new(),
                selected_id: None,
            }),
            cx,
        );
    }

    /// 测速页：开始测速（上游 `startTest`）。无网络探测后端时与上游「服务抛错」
    /// 一致：进入 `Latency` 阶段后以失败结果收尾（显示 `_FailureBanner`）。
    fn speed_test_start(&mut self, _w: &mut Window, cx: &mut Context<Self>) {
        self.store.mutate_speed_test(|st| {
            st.begin_test();
            if st.running {
                st.finish(stellaris_core::speed_test::SpeedTestResult::failure(
                    "测速服务暂不可用",
                ));
            }
        });
        cx.notify();
    }

    /// VPN 路由页：添加（上游 `_editRoute(index: null)`）。
    fn vpn_route_add(&mut self, _w: &mut Window, cx: &mut Context<Self>) {
        self.open_overlay(
            Overlay::VpnRouteEdit(crate::routing::VpnRouteEditSpec {
                index: None,
                value: String::new(),
                error: None,
            }),
            cx,
        );
    }

    /// VPN 路由页：编辑（上游 `_editRoute(index: i, initial: cidr)`）。
    fn vpn_route_edit(&mut self, index: usize, _w: &mut Window, cx: &mut Context<Self>) {
        let value = self
            .store
            .snapshot()
            .vpn_routes
            .get(index)
            .cloned()
            .unwrap_or_default();
        self.open_overlay(
            Overlay::VpnRouteEdit(crate::routing::VpnRouteEditSpec {
                index: Some(index),
                value,
                error: None,
            }),
            cx,
        );
    }

    /// VPN 路由页：删除（上游 `_deleteRoute` → `showDialog('删除路由')`）。
    fn vpn_route_delete(&mut self, index: usize, _w: &mut Window, cx: &mut Context<Self>) {
        let cidr = self
            .store
            .snapshot()
            .vpn_routes
            .get(index)
            .cloned()
            .unwrap_or_default();
        self.open_overlay(
            Overlay::Confirm(crate::routing::ConfirmSpec {
                title: "删除路由".to_string(),
                content: format!("确定删除「{cidr}」？下次进房后生效。"),
                confirm_label: "删除".to_string(),
                cancel_label: "取消".to_string(),
                action: crate::routing::ConfirmAction::DeleteVpnRoute(index),
            }),
            cx,
        );
    }

    /// 处理弹窗动作（由 `overlays::render_overlay` 的 `on_action` 分派）。
    fn handle_overlay_action(&mut self, action: &str, cx: &mut Context<Self>) {
        match action {
            "focus" => {
                self.dialog_focused = true;
                cx.notify();
                return;
            }
            "toast_action" => {
                // 「撤销」：把刚移除的收藏放回去（上游 `onAction: () => upsertBookmark(existing)`）。
                if let Some(b) = self.pending_undo.take() {
                    self.store.mutate(|s| {
                        if !s.bookmarks.iter().any(|x| x.id == b.id) {
                            s.bookmarks.push(b);
                        }
                    });
                }
                self.toast = None;
                cx.notify();
                return;
            }
            "festival_badge" => {
                // 上游 `showFestivalCard`：桌面端先播放系统提示音，再弹祝福卡片。
                let snapshot = self.store.snapshot();
                let name = snapshot.username.trim().to_string();
                if let Some(f) = snapshot.today_festival() {
                    let (y, m, d) = snapshot.today();
                    let spec = crate::routing::FestivalCardSpec {
                        name: f.name,
                        icon_codepoint: crate::icons::festival_icon_codepoint(f.icon.name()),
                        color_rgb: f.color,
                        mood: f.mood,
                        greeting: f.greeting_for(y, m, d, &name),
                    };
                    self.open_overlay(Overlay::FestivalCard(spec), cx);
                }
                return;
            }
            "confirm" => {
                self.run_confirm_action(cx);
                return;
            }
            "submit" => {
                self.submit_overlay(cx);
                return;
            }
            "escape" => {
                self.close_overlay(cx);
                return;
            }
            "toggle_pin" => {
                if let Overlay::BookmarkEdit(spec) = &mut self.overlay {
                    spec.bookmark.pinned = !spec.bookmark.pinned;
                }
                cx.notify();
                return;
            }
            "bookmark" => {
                // 上游 `_handleBookmarkRoom`：已收藏 → 取消收藏（Toast + 撤销）；未收藏 → 收藏。
                let payload = match &self.overlay {
                    Overlay::ShareRoom(spec) => {
                        let game = spec.game_name.clone();
                        crate::routing::payload_for_bookmark(&game, &self.store.snapshot())
                    }
                    _ => stellaris_core::RoomInvitePayload::default(),
                };
                let existing = self
                    .store
                    .snapshot()
                    .bookmarks
                    .iter()
                    .find(|b| b.matches_payload(&payload))
                    .cloned();
                match existing {
                    Some(b) => {
                        self.store.mutate(|s| s.bookmarks.retain(|x| x.id != b.id));
                        self.close_overlay(cx);
                        self.show_toast(format!("已从收藏移除：{}", b.custom_name), Some("撤销"), cx);
                        self.pending_undo = Some(b);
                        return;
                    }
                    None => {
                        let name = payload.auto_bookmark_name();
                        let snap = self.store.snapshot();
                        let taken: Vec<String> =
                            snap.bookmarks.iter().map(|b| b.custom_name.clone()).collect();
                        let unique = stellaris_core::unique_bookmark_name(&taken, &name);
                        let id = snap.bookmarks.iter().map(|b| b.id).max().unwrap_or(0) + 1;
                        self.store.mutate(|s| {
                            s.bookmarks.push(stellaris_core::Bookmark::new(id, unique.clone(), payload));
                        });
                        self.close_overlay(cx);
                        self.show_toast(format!("已加入收藏：{unique}"), None, cx);
                        return;
                    }
                }
            }
            "share" => {
                // 上游调用系统分享面板；桌面 GPUI 端口无 share_plus 等价物，关闭弹窗。
                self.close_overlay(cx);
                return;
            }
            "join_temp" | "join_save" => {
                let raw = self.dialog_text.trim().to_string();
                if raw.is_empty() {
                    if let Overlay::JoinRoom(spec) = &mut self.overlay {
                        spec.error = Some("请输入邀请链接或短码".to_string());
                    }
                    cx.notify();
                    return;
                }
                if action == "join_save" {
                    if let Overlay::JoinRoom(spec) = &mut self.overlay {
                        spec.error = Some("解析邀请失败：短码服务暂不可用".to_string());
                    }
                    cx.notify();
                    return;
                }
                if let Overlay::JoinRoom(spec) = &mut self.overlay {
                    spec.error = Some("加入失败：短码服务暂不可用".to_string());
                }
                cx.notify();
                return;
            }
            "request_adapt" => {
                cx.open_url(stellaris_core::GITHUB_GAME_ADAPT_ISSUE_URL);
                return;
            }
            "grant" => {
                // 上游经 polkit 授权；本端口无 capability 服务，走「授权失败」Toast 语义：
                // 关闭提示并复用 Notice 说明。
                self.open_overlay(
                    Overlay::Notice(crate::routing::NoticeSpec {
                        title: "授权失败".to_string(),
                        message: "系统缺少 setcap 命令，请先安装 libcap".to_string(),
                        button_label: "知道了".to_string(),
                    }),
                    cx,
                );
                return;
            }
            _ => {}
        }
        if let Some(id) = action.strip_prefix("select:") {
            if let Overlay::CreateRoom(spec) = &mut self.overlay {
                spec.selected_id = Some(id.to_string());
            }
            cx.notify();
            return;
        }
        if let Some(idx) = action.strip_prefix("theme:") {
            if let Ok(i) = idx.parse::<u8>() {
                // 主题选择：beginReveal（原点上游取列表项中心，这里取窗口中心）。
                if let Overlay::ThemePicker(spec) = &self.overlay {
                    let from = spec.current;
                    let to = stellaris_core::ThemeId::from_index(i);
                    let origin = (self.width / 2.0, self.height / 2.0);
                    self.overlay = Overlay::None;
                    self.begin_theme_reveal(from, to, origin, cx);
                }
            }
            return;
        }
        if let Some(idx) = action.strip_prefix("bookmark:") {
            if let Ok(i) = idx.parse::<i64>() {
                if let Overlay::BookmarkPicker(spec) = &mut self.overlay {
                    spec.current_id = Some(i);
                    self.store.mutate(|s| s.settings.auto_enter_bookmark_id = Some(i));
                    self.close_overlay(cx);
                }
            }
            return;
        }
        if let Some(endpoint) = action.strip_prefix("node:") {
            let endpoint = endpoint.to_string();
            self.store.mutate_speed_test(|st| {
                if let Some(n) = st.nodes.iter().find(|n| n.endpoint() == endpoint).cloned() {
                    st.select_node(n);
                }
            });
            self.close_overlay(cx);
            return;
        }
        self.overlay = Overlay::None;
        cx.notify();
    }

    /// 确认弹窗的确认动作（按 `ConfirmAction` 分派）。
    fn run_confirm_action(&mut self, cx: &mut Context<Self>) {
        let spec = match &self.overlay {
            Overlay::Confirm(spec) => spec.clone(),
            _ => return,
        };
        match spec.action {
            crate::routing::ConfirmAction::LeaveRoom => {
                self.store.set_session(None);
                self.store.set_phase(stellaris_core::ConnectionPhase::Idle);
            }
            crate::routing::ConfirmAction::RemoveBookmark(id) => {
                self.store.mutate(|s| s.bookmarks.retain(|b| b.id != id));
            }
            crate::routing::ConfirmAction::DeleteServer(id) => {
                self.store.mutate(|s| s.servers.retain(|srv| srv.id != id));
            }
            crate::routing::ConfirmAction::ClearBookmarks => {
                self.store.mutate(|s| s.bookmarks.clear());
            }
            crate::routing::ConfirmAction::CloseUac => {}
            crate::routing::ConfirmAction::DeleteVpnRoute(i) => self.store.remove_vpn_route(i),
        }
        self.overlay = Overlay::None;
        cx.notify();
    }

    /// 输入类弹窗的「保存 / 提交」（按 `Overlay` 校验并写回状态仓；校验失败写入 error）。
    fn submit_overlay(&mut self, cx: &mut Context<Self>) {
        let text = self.dialog_text.trim().to_string();
        match &self.overlay {
            Overlay::BookmarkName(_) => {
                if text.is_empty() {
                    return;
                }
                let name = text;
                let mut saved_name = name.clone();
                self.store.mutate(|s| {
                    let payload = crate::routing::current_payload(s);
                    let taken: Vec<String> =
                        s.bookmarks.iter().map(|b| b.custom_name.clone()).collect();
                    let unique = stellaris_core::unique_bookmark_name(&taken, &name);
                    let id = s.bookmarks.iter().map(|b| b.id).max().unwrap_or(0) + 1;
                    saved_name = unique.clone();
                    s.bookmarks.push(stellaris_core::Bookmark::new(id, unique, payload));
                });
                self.close_overlay(cx);
                self.show_toast(format!("已加入收藏：{saved_name}"), None, cx);
            }
            Overlay::BookmarkEdit(spec) => {
                if text.is_empty() {
                    return;
                }
                let id = spec.bookmark.id;
                let pinned = spec.bookmark.pinned;
                self.store.mutate(|s| {
                    if let Some(b) = s.bookmarks.iter_mut().find(|b| b.id == id) {
                        b.custom_name = text.clone();
                        b.pinned = pinned;
                    }
                });
                self.close_overlay(cx);
            }
            Overlay::EditProfile(_) => {
                let name = self.dialog_text.trim().to_string();
                if name.is_empty() {
                    // 上游 `showAppToast(context, '请输入昵称')`。
                    self.show_toast("请输入昵称", None, cx);
                    return;
                }
                self.store.mutate(|s| {
                    s.username = name.clone();
                    s.settings.nickname = name;
                });
                self.close_overlay(cx);
                self.show_toast("资料已更新", None, cx);
            }
            Overlay::VirtualIp(spec) => {
                let err = if spec.ipv6 {
                    stellaris_core::validators::validate_ipv6(&self.dialog_text)
                } else {
                    stellaris_core::validators::validate_ipv4(&self.dialog_text)
                };
                if let Some(e) = err {
                    if let Overlay::VirtualIp(spec) = &mut self.overlay {
                        spec.error = Some(e);
                    }
                    cx.notify();
                    return;
                }
                let value = self.dialog_text.trim().to_string();
                let ipv6 = spec.ipv6;
                self.store.mutate(|s| {
                    if ipv6 {
                        s.settings.virtual_ipv6 = value.clone();
                    } else {
                        s.settings.virtual_ip = value.clone();
                    }
                });
                self.close_overlay(cx);
            }
            Overlay::VpnRouteEdit(spec) => {
                if let Some(e) = stellaris_core::validators::validate_cidr(&self.dialog_text) {
                    if let Overlay::VpnRouteEdit(spec) = &mut self.overlay {
                        spec.error = Some(e);
                    }
                    cx.notify();
                    return;
                }
                let value = self.dialog_text.trim().to_string();
                match spec.index {
                    None => self.store.add_vpn_route(value),
                    Some(i) => self.store.update_vpn_route(i, value),
                }
                self.close_overlay(cx);
            }
            Overlay::CreateRoom(spec) => {
                let selected = spec.selected_id.clone().or_else(|| {
                    stellaris_core::picker_items(&spec.catalog)
                        .first()
                        .map(|g| g.id.clone())
                });
                let Some(id) = selected else { return };
                let game = spec.catalog.iter().find(|g| g.id == id).cloned();
                self.store.mutate(|s| {
                    if let Some(g) = game {
                        let mut session = stellaris_core::ActiveRoomSession::default();
                        session.game_id = g.id.clone();
                        session.game_name = g.display_name();
                        s.session = Some(session);
                    }
                    s.phase = stellaris_core::ConnectionPhase::Linking;
                });
                self.close_overlay(cx);
                // 上游：`createAndConnect` 成功后 `showAppToast('已开房，去分享发给好友')`。
                self.show_toast("已开房，去分享发给好友", None, cx);
            }
            _ => {
                self.close_overlay(cx);
            }
        }
    }

    /// 输入类弹窗按键（`backspace` / `char` / `submit` / `escape`）。
    fn handle_dialog_key(&mut self, kind: &str, ch: Option<char>, cx: &mut Context<Self>) {
        match kind {
            "backspace" => {
                self.dialog_text.pop();
                self.clear_overlay_error();
            }
            "char" => {
                if let Some(c) = ch {
                    // 上游 `maxLength`：资料昵称 16；其余输入框不限制。
                    let max = if matches!(self.overlay, Overlay::EditProfile(_)) { 16 } else { 0 };
                    if max == 0 || self.dialog_text.chars().count() < max {
                        self.dialog_text.push(c);
                    }
                }
                self.clear_overlay_error();
            }
            "submit" => {
                self.submit_overlay(cx);
                return;
            }
            "escape" => {
                self.close_overlay(cx);
                return;
            }
            _ => {}
        }
        // 输入同步回规格（建房搜索 / 节点搜索），驱动列表过滤。
        match &mut self.overlay {
            Overlay::CreateRoom(spec) => spec.query = self.dialog_text.clone(),
            Overlay::SpeedNodePicker(spec) => spec.query = self.dialog_text.clone(),
            _ => {}
        }
        cx.notify();
    }

    fn clear_overlay_error(&mut self) {
        match &mut self.overlay {
            Overlay::VirtualIp(spec) => spec.error = None,
            Overlay::VpnRouteEdit(spec) => spec.error = None,
            Overlay::JoinRoom(spec) => spec.error = None,
            _ => {}
        }
    }
}

/// `Curves.easeOutCubic`。
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// `Curves.easeInCubic`。
pub fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

/// `Curves.easeOutBack`（带轻微过冲；上游用于按压反馈 scale）。
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// 状态仓的只读快照辅助（保持和 Shell 同源访问）。
pub fn snapshot_of(store: &Store) -> stellaris_core::AppState {
    store.snapshot()
}

/// 未使用占位（保证 exports 展示完整）。
#[allow(dead_code)]
pub fn _marker() -> ElementId {
    ElementId::Name(SharedString::new_static("shell"))
}

/// 页签对应的 `Stateful<Div>` 空占位（防止未使用导入警告）。
#[allow(dead_code)]
pub fn _stateful_marker(el: Stateful<Div>) -> Stateful<Div> {
    el
}

/// 实体引用占位。
#[allow(dead_code)]
pub fn _entity_marker(e: &Entity<Shell>) -> &Entity<Shell> {
    e
}
