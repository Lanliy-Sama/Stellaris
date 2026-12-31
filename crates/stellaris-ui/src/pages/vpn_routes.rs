//! 自定义 VPN 路由页（上游 `VpnRoutesPage`，Android 专属二级页，桌面端口保留同等结构）。
//!
//! 几何逐项对账：
//! - `AppBar('自定义 VPN 路由')` + 右侧 `IconButton(add)`；
//! - 空态：`EmptyState(route_outlined, '尚未添加额外路由', '默认仍包含虚拟网段、组播与广播',
//!   actionLabel '添加路由')`（`actionStyle` 默认 tonal）；
//! - 列表：`ListView.separated(padding (24, 20, 24, 24), separator 8)`，每项
//!   `AstralCard(padding: zero)` + M3 `ListTile(leading lan_outlined, title cidr,
//!   subtitle '写入 Android VpnService', trailing [edit_outlined, delete_outline])`，
//!   图标按上游 `listTileTheme.iconColor` 取 accent。

use crate::icons::icon;
use crate::theme::{dims, Palette};
use crate::widgets::card::{card_surface, CARD_RADIUS};
use crate::widgets::states::{empty_state, EmptyActionStyle};
use gpui::{div, px, AnyElement, Div, IntoElement, ParentElement, Styled};
use std::rc::Rc;
use stellaris_core::AppState;

/// 页面回调：`on_add()` / `on_edit(index)` / `on_delete(index)`，均由 Shell 接到对应 Overlay。
pub type PageCallback = Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>;

/// 页面入口。
pub fn render(
    state: &AppState,
    palette: &Palette,
    on_back: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    on_add: PageCallback,
    on_edit: Rc<dyn Fn(usize, &mut gpui::Window, &mut gpui::App)>,
    on_delete: Rc<dyn Fn(usize, &mut gpui::Window, &mut gpui::App)>,
) -> Div {
    let add_for_bar = on_add.clone();
    let add = crate::pages::subpage::icon_button(
        palette,
        "vpn-add",
        icon::I_ADD,
        None,
        true,
        move |_ev, w, c| add_for_bar(w, c),
    );
    let bar = crate::pages::subpage::app_bar(
        palette,
        "自定义 VPN 路由",
        vec![add.into_any_element()],
        on_back,
    );

    let routes = &state.vpn_routes;
    let body: Div = if routes.is_empty() {
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .items_center()
            .justify_center()
            .child(empty_state(
                palette,
                icon::I_ROUTE_OUTLINED,
                64.0,
                "尚未添加额外路由",
                Some("默认仍包含虚拟网段、组播与广播"),
                Some((
                    "添加路由",
                    None,
                    EmptyActionStyle::Tonal,
                    Box::new(move |w, c| on_add(w, c)),
                )),
            ))
    } else {
        let mut list = div()
            .flex()
            .flex_col()
            .items_stretch()
            .pt(px(dims::PAGE_PADDING_V))
            .pl(px(dims::PAGE_PADDING_H))
            .pr(px(dims::PAGE_PADDING_H))
            .pb(px(dims::SPACE24));
        for (i, cidr) in routes.iter().enumerate() {
            if i > 0 {
                list = list.child(div().h(px(dims::SPACE8)));
            }
            let edit_cb = on_edit.clone();
            let del_cb = on_delete.clone();
            let edit_btn = crate::pages::subpage::icon_button(
                palette,
                format!("vpn-edit-{i}"),
                icon::I_EDIT_OUTLINED,
                Some(palette.accent),
                true,
                move |_ev, w, c| edit_cb(i, w, c),
            );
            let del_btn = crate::pages::subpage::icon_button(
                palette,
                format!("vpn-delete-{i}"),
                icon::I_DELETE_OUTLINE,
                Some(palette.accent),
                true,
                move |_ev, w, c| del_cb(i, w, c),
            );
            let trailing: Vec<AnyElement> = vec![
                edit_btn.into_any_element(),
                del_btn.into_any_element(),
            ];
            let tile = crate::pages::subpage::two_line_tile(
                palette,
                Some(palette.accent),
                Some(icon::I_LAN_OUTLINED),
                cidr,
                "写入 Android VpnService",
                trailing,
            );
            list = list.child(card_surface(palette, CARD_RADIUS, true).child(tile));
        }
        div()
            .id("vpn-routes-scroll")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .child(list)
    };

    crate::pages::subpage::sub_page(palette, bar, body)
}
