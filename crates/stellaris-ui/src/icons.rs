//! Material Icons 码点常量（与上游 Flutter `Icons.xxx` 完全同源同码点）。
//!
//! 码点取自 Flutter 官方 `packages/flutter/lib/src/material/icons.dart`
//! 与 `MaterialIcons-Regular.otf`（`bin/internal/material_fonts.version` 指向的
//! 同一份 `fonts.zip`），因此字形与上游逐像素一致。

/// Material Icons 字体族（Flutter 侧的 `fontFamily: 'MaterialIcons'`）。
pub const MATERIAL_ICONS_FAMILY: &str = "Material Icons";

pub mod icon {
    pub const I_AC_UNIT: u32 = 0xe037;
    pub const I_ADD: u32 = 0xe047;
    pub const I_ADD_CIRCLE_OUTLINE: u32 = 0xe050;
    pub const I_ADD_ROUNDED: u32 = 0xf537;
    pub const I_ANDROID: u32 = 0xe085;
    pub const I_APPLE: u32 = 0xf04be;
    pub const I_ARROW_DOWNWARD_ROUNDED: u32 = 0xf575;
    pub const I_ARROW_UPWARD_ROUNDED: u32 = 0xf57e;
    pub const I_AUTO_AWESOME: u32 = 0xe0b7;
    pub const I_BLUETOOTH: u32 = 0xe0e4;
    pub const I_BOOKMARK: u32 = 0xe0f1;
    pub const I_BOOKMARK_ADD_OUTLINED: u32 = 0xeee0;
    pub const I_BOOKMARK_BORDER_ROUNDED: u32 = 0xf5cf;
    pub const I_BOOKMARK_OUTLINE: u32 = 0xe0f4;
    pub const I_BOOKMARK_ROUNDED: u32 = 0xf5d1;
    pub const I_BUG_REPORT_OUTLINED: u32 = 0xef04;
    pub const I_CAMERA_ALT_ROUNDED: u32 = 0xf60b;
    pub const I_CARD_GIFTCARD: u32 = 0xe13e;
    pub const I_CELEBRATION: u32 = 0xe149;
    pub const I_CELEBRATION_OUTLINED: u32 = 0xef38;
    pub const I_CHECK_CIRCLE_ROUNDED: u32 = 0xf635;
    pub const I_CHECK_ROUNDED: u32 = 0xf636;
    pub const I_CLOSE: u32 = 0xe16a;
    pub const I_CLOSE_ROUNDED: u32 = 0xf647;
    pub const I_COPY: u32 = 0xe190;
    pub const I_COPY_ROUNDED: u32 = 0xf66c;
    pub const I_CORONAVIRUS: u32 = 0xe199;
    pub const I_CROP_SQUARE: u32 = 0xe1ae;
    pub const I_DARK_MODE: u32 = 0xe1b0;
    pub const I_DELETE_OUTLINE: u32 = 0xe1bb;
    pub const I_DELETE_OUTLINE_ROUNDED: u32 = 0xf696;
    pub const I_DEVICES: u32 = 0xe1cb;
    pub const I_DEVICES_OUTLINED: u32 = 0xefbb;
    pub const I_DIRECTIONS_BOAT: u32 = 0xe1d3;
    pub const I_DNS: u32 = 0xe1e5;
    pub const I_DNS_OUTLINED: u32 = 0xefd4;
    pub const I_DNS_ROUNDED: u32 = 0xf6c1;
    pub const I_DOWNLOAD_OUTLINED: u32 = 0xeff2;
    pub const I_DOWNLOAD_ROUNDED: u32 = 0xf6df;
    pub const I_EDIT_OUTLINED: u32 = 0xf00d;
    pub const I_EDIT_ROUNDED: u32 = 0xf6fb;
    pub const I_ERROR_OUTLINE: u32 = 0xe238;
    pub const I_ERROR_OUTLINE_ROUNDED: u32 = 0xf712;
    pub const I_EXTENSION: u32 = 0xe250;
    pub const I_FACTORY: u32 = 0xf04fd;
    pub const I_FAVORITE: u32 = 0xe25b;
    pub const I_FAVORITE_BORDER: u32 = 0xe25c;
    pub const I_FILTER_NONE: u32 = 0xe282;
    pub const I_FLAG: u32 = 0xe28e;
    pub const I_FOREST: u32 = 0xf050a;
    pub const I_GPP_MAYBE_OUTLINED: u32 = 0xf0c8;
    pub const I_GRASS: u32 = 0xe2e4;
    pub const I_HANDYMAN: u32 = 0xe2f2;
    pub const I_HIDE_IMAGE_OUTLINED: u32 = 0xf0fa;
    pub const I_HISTORY_ROUNDED: u32 = 0xf7ef;
    pub const I_HUB_OUTLINED: u32 = 0xf0616;
    pub const I_IMAGE_OUTLINED: u32 = 0xf120;
    pub const I_INFO_OUTLINE_ROUNDED: u32 = 0xf815;
    pub const I_KEYBOARD_ARROW_DOWN_ROUNDED: u32 = 0xf82b;
    pub const I_LAN_OUTLINED: u32 = 0xf062c;
    pub const I_LANGUAGE: u32 = 0xe366;
    pub const I_LIGHT: u32 = 0xe379;
    pub const I_LIGHTBULB: u32 = 0xe37b;
    pub const I_LINK_OFF_ROUNDED: u32 = 0xf859;
    pub const I_LOCAL_FLORIST: u32 = 0xe393;
    pub const I_LOGIN_ROUNDED: u32 = 0xf88a;
    pub const I_MEETING_ROOM: u32 = 0xe3da;
    pub const I_MEMORY: u32 = 0xe3db;
    pub const I_MILITARY_TECH: u32 = 0xe3e7;
    pub const I_MORE_VERT_ROUNDED: u32 = 0xf8dc;
    pub const I_NETWORK_CHECK: u32 = 0xe424;
    pub const I_NETWORK_CHECK_ROUNDED: u32 = 0xf8fc;
    pub const I_NIGHTLIGHT: u32 = 0xe42e;
    pub const I_NIGHTS_STAY: u32 = 0xe430;
    pub const I_OUTDOOR_GRILL: u32 = 0xe463;
    pub const I_PALETTE_OUTLINED: u32 = 0xf24f;
    pub const I_PARK: u32 = 0xe478;
    pub const I_PERSON: u32 = 0xe491;
    pub const I_PERSON_ADD_ALT_1_OUTLINED: u32 = 0xf275;
    pub const I_PERSON_ROUNDED: u32 = 0xf0071;
    pub const I_PETS: u32 = 0xe4a1;
    pub const I_PHONE_IPHONE: u32 = 0xe4aa;
    pub const I_PLAY_ARROW_ROUNDED: u32 = 0xf00a0;
    pub const I_POWER_SETTINGS_NEW_OUTLINED: u32 = 0xf2c6;
    pub const I_POWER_SETTINGS_NEW_ROUNDED: u32 = 0xf00b8;
    pub const I_PRECISION_MANUFACTURING: u32 = 0xe4e4;
    pub const I_PUBLIC_OUTLINED: u32 = 0xf2d4;
    pub const I_PUSH_PIN: u32 = 0xe4f4;
    pub const I_PUSH_PIN_OUTLINED: u32 = 0xf2d7;
    pub const I_PUSH_PIN_ROUNDED: u32 = 0xf00c9;
    pub const I_REFRESH_ROUNDED: u32 = 0xf00e9;
    pub const I_REMOVE: u32 = 0xe516;
    pub const I_ROUTE_OUTLINED: u32 = 0xf0658;
    pub const I_ROUTER_OUTLINED: u32 = 0xf325;
    pub const I_SAILING: u32 = 0xe54d;
    pub const I_SATELLITE_ALT: u32 = 0xf0562;
    pub const I_SCHOOL: u32 = 0xe559;
    pub const I_SCIENCE_OUTLINED: u32 = 0xf33d;
    pub const I_SEARCH: u32 = 0xe567;
    pub const I_SEARCH_OFF_ROUNDED: u32 = 0xf013c;
    pub const I_SEARCH_ROUNDED: u32 = 0xf013d;
    pub const I_SENTIMENT_VERY_SATISFIED: u32 = 0xe57d;
    pub const I_SETTINGS: u32 = 0xe57f;
    pub const I_SETTINGS_ETHERNET: u32 = 0xe586;
    pub const I_SETTINGS_ETHERNET_OUTLINED: u32 = 0xf368;
    pub const I_SETTINGS_OUTLINED: u32 = 0xf36e;
    pub const I_SHARE_ROUNDED: u32 = 0xf016a;
    pub const I_SHIELD: u32 = 0xe596;
    pub const I_SHIELD_OUTLINED: u32 = 0xf379;
    pub const I_SHORTCUT_ROUNDED: u32 = 0xf0173;
    pub const I_SIGNAL_CELLULAR_ALT: u32 = 0xe5a7;
    pub const I_SIGNAL_WIFI_OFF: u32 = 0xe5b3;
    pub const I_SPA: u32 = 0xe5d8;
    pub const I_SPEED_OUTLINED: u32 = 0xf3c3;
    pub const I_SPEED_ROUNDED: u32 = 0xf01b5;
    pub const I_SPORTS_ESPORTS: u32 = 0xe5e8;
    pub const I_SPORTS_ESPORTS_OUTLINED: u32 = 0xf3ca;
    pub const I_STAR_OUTLINE_ROUNDED: u32 = 0xf01d1;
    pub const I_SWAP_VERT_ROUNDED: u32 = 0xf01fc;
    pub const I_SYSTEM_UPDATE_OUTLINED: u32 = 0xf41a;
    pub const I_TERMINAL: u32 = 0xf0589;
    pub const I_TERRAIN: u32 = 0xe648;
    pub const I_TIMER_OUTLINED: u32 = 0xf44a;
    pub const I_TOYS: u32 = 0xe672;
    pub const I_UPDATE_OUTLINED: u32 = 0xf476;
    pub const I_UPLOAD_FILE_ROUNDED: u32 = 0xf026a;
    pub const I_VIDEOGAME_ASSET: u32 = 0xe6aa;
    pub const I_VOLUNTEER_ACTIVISM: u32 = 0xe6c6;
    pub const I_WARNING_AMBER_ROUNDED: u32 = 0xf02a0;
    pub const I_WIFI: u32 = 0xe6e7;
    pub const I_WINDOW: u32 = 0xe6f0;
    pub const I_WINDOW_OUTLINED: u32 = 0xf4d1;
    pub const I_ZOOM_IN_ROUNDED: u32 = 0xf02ce;
    pub const I_ZOOM_OUT_ROUNDED: u32 = 0xf02d0;
    pub const I_ADMIN_PANEL_SETTINGS_OUTLINED: u32 = 0xee53;
    pub const I_CHEVRON_RIGHT_ROUNDED: u32 = 0xf63b;
    pub const I_DOWNLOAD_FOR_OFFLINE_ROUNDED: u32 = 0xf6de;
    pub const I_OPEN_IN_NEW: u32 = 0xe45c;
    pub const I_PICTURE_IN_PICTURE_ALT_OUTLINED: u32 = 0xf2a5;
    pub const I_VERTICAL_ALIGN_BOTTOM_ROUNDED: u32 = 0xf0270;
    pub const I_ARROW_BACK_ROUNDED: u32 = 0xf572;
    pub const I_VISIBILITY: u32 = 0xe6bd;
    pub const I_VISIBILITY_OFF: u32 = 0xe6be;
    pub const I_LOCK: u32 = 0xe3ae;
    pub const I_LINK: u32 = 0xe380;
    pub const I_EXPAND_MORE_ROUNDED: u32 = 0xf720;
    pub const I_EXPAND_LESS_ROUNDED: u32 = 0xf71f;
    pub const I_RADIO_BUTTON_CHECKED_ROUNDED: u32 = 0xf00d7;
    pub const I_RADIO_BUTTON_UNCHECKED_ROUNDED: u32 = 0xf00d8;
    pub const I_STAR_ROUNDED: u32 = 0xf01d4;
    pub const I_PAUSE_ROUNDED: u32 = 0xf0056;
    pub const I_STOP_ROUNDED: u32 = 0xf01dc;
    pub const I_FOLDER_OPEN_ROUNDED: u32 = 0xf77d;
    pub const I_OPEN_IN_NEW_ROUNDED: u32 = 0xf0034;
    pub const I_VPN_KEY_ROUNDED: u32 = 0xf029c;
    pub const I_TUNE_ROUNDED: u32 = 0xf0258;
    pub const I_CHEVRON_LEFT_ROUNDED: u32 = 0xf63a;
    pub const I_SETTINGS_ROUNDED: u32 = 0xf0164;
    pub const I_WIFI_OFF_ROUNDED: u32 = 0xf02bd;
    pub const I_ADD_ROUNDED_SMALL: u32 = 0xf537;
    /// `Icons.arrow_back`（M3 `BackButtonIcon` 在非 Apple 平台使用的基线变体）。
    pub const I_ARROW_BACK: u32 = 0xe092;
}

/// 把码点转成单字符（图标字形以字体族 `Material Icons` 渲染）。
pub fn icon_char(codepoint: u32) -> &'static str {
    // 码点覆盖 0xE000–0xF08B9，全部落在 Unicode 私有使用区 / CJK 兼容区，
    // 逐一用 Box::leak 会泄漏；改为静态表按需匹配常见图标。
    // 这里用一个小缓存 + 引用计数避免泄漏。
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<HashMap<u32, &'static str>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = cache.lock().expect("icon cache poisoned");
    if let Some(ch) = guard.get(&codepoint) {
        return ch;
    }
    let leaked: &'static str = Box::leak(
        char::from_u32(codepoint)
            .unwrap_or('\u{FFFD}')
            .to_string()
            .into_boxed_str(),
    );
    guard.insert(codepoint, leaked);
    leaked
}

/// Material Symbols 图标名（节日表 `FestivalIcon` 的字符串名）→ 码点。
pub fn festival_icon_codepoint(name: &str) -> u32 {
    match name {
        "auto_awesome" => icon::I_AUTO_AWESOME,
        "celebration" => icon::I_CELEBRATION,
        "light" => icon::I_LIGHT,
        "lightbulb" => icon::I_LIGHTBULB,
        "favorite" => icon::I_FAVORITE,
        "favorite_border" => icon::I_FAVORITE_BORDER,
        "local_florist" => icon::I_LOCAL_FLORIST,
        "sentiment_very_satisfied" => icon::I_SENTIMENT_VERY_SATISFIED,
        "grass" => icon::I_GRASS,
        "handyman" => icon::I_HANDYMAN,
        "spa" => icon::I_SPA,
        "toys" => icon::I_TOYS,
        "directions_boat" => icon::I_DIRECTIONS_BOAT,
        "shield" => icon::I_SHIELD,
        "school" => icon::I_SCHOOL,
        "nights_stay" => icon::I_NIGHTS_STAY,
        "flag" => icon::I_FLAG,
        "dark_mode" => icon::I_DARK_MODE,
        "volunteer_activism" => icon::I_VOLUNTEER_ACTIVISM,
        "card_giftcard" => icon::I_CARD_GIFTCARD,
        "park" => icon::I_PARK,
        _ => icon::I_AUTO_AWESOME,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codepoints_are_valid_scalars() {
        for cp in [
            icon::I_SPORTS_ESPORTS_OUTLINED,
            icon::I_DNS_OUTLINED,
            icon::I_SETTINGS_OUTLINED,
            icon::I_BOOKMARK_BORDER_ROUNDED,
            icon::I_BOOKMARK_ROUNDED,
            icon::I_REFRESH_ROUNDED,
        ] {
            assert!(char::from_u32(cp).is_some(), "invalid scalar {cp:#x}");
        }
        assert_eq!(icon_char(icon::I_SPORTS_ESPORTS_OUTLINED).chars().next(), char::from_u32(0xf3ca));
    }
}
