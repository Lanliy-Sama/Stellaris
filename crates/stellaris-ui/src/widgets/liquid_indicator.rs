//! 导航指示器绘制（上游 `LiquidNavPainter` 的 GPUI 端口；实现见 `crate::liquid`）。
//!
//! 该模块转出 `liquid::indicator_element` 与 `LiquidIndicator`，让 `nav` 模块
//! 以与上游相同的文件职责组织代码。

pub use crate::liquid::{
    icon_color, indicator_element, label_color, Axis, LiquidIndicator, LiquidNav,
};
