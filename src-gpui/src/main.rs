//! GPUI anchor: replicate HomePage UserIpBox card, verify compile + headless screenshot + pixel alignment.
//! All values from docs/specs/home.md. 1px = 1px.

use gpui::{
    App, AppContext, Bounds, Context, IntoElement, ParentElement, QuitMode, Render, SharedString,
    Styled, TaskExt, Window, WindowBounds, WindowOptions, div, px, size,
};
use gpui_platform::application;

const C_PRIMARY: gpui::Hsla = gpui::hsla(0.62, 0.62, 0.49, 1.0);
const C_ON_SURFACE: gpui::Hsla = gpui::hsla(0.0, 0.0, 0.12, 1.0);
const C_SURFACE: gpui::Hsla = gpui::hsla(0.0, 0.0, 0.98, 1.0);
const C_OUTLINE: gpui::Hsla = gpui::hsla(0.0, 0.0, 0.85, 1.0);

struct Anchor {
    title: SharedString,
}

impl Render for Anchor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(C_SURFACE)
            .p(px(14.0))
            .font_family("MiSans")
            .child(
                div()
                    .w(px(720.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(C_OUTLINE)
                    .bg(gpui::white())
                    .p(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded_full()
                                    .bg(C_PRIMARY),
                            )
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .text_color(C_ON_SURFACE)
                                    .child(self.title.clone()),
                            ),
                    )
                    .child(div().h(px(14.0)))
                    .child(
                        div()
                            .w_full()
                            .h(px(56.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(C_PRIMARY)
                            .px(px(12.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(C_PRIMARY)
                                    .child("username"),
                            )
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .text_color(C_ON_SURFACE)
                                    .child("Stellaris"),
                            ),
                    )
                    .child(div().h(px(14.0)))
                    .child(
                        div()
                            .w_full()
                            .h(px(56.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(C_OUTLINE)
                            .px(px(12.0))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(C_PRIMARY)
                                    .child("select room"),
                            )
                            .child(
                                div()
                                    .text_size(px(16.0))
                                    .text_color(C_ON_SURFACE)
                                    .child("select room"),
                            ),
                    ),
            )
    }
}

fn main() {
    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let fonts: Vec<std::borrow::Cow<'static, [u8]>> = vec![
                std::borrow::Cow::Borrowed(include_bytes!("../../public/fonts/MiSans-Regular.ttf")),
                std::borrow::Cow::Borrowed(include_bytes!("../../public/fonts/MiSans-Demibold.ttf")),
            ];
            if let Err(error) = cx.text_system().add_fonts(fonts) {
                eprintln!("font load failed: {error:#}");
            }
            let bounds = Bounds::centered(None, size(px(1280.0), px(860.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| cx.new(|_| Anchor { title: "user info".into() }),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
