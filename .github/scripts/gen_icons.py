#!/usr/bin/env python3
"""Generate icons_data.rs from the official Material Icons SVGs.

Flutter renders `Icons.*` from the MaterialIcons font, which is built from the
same master artwork as the per-icon 24px SVGs in google/material-design-icons
(tag 4.0.0, the last tag that still ships them). Using those SVG paths gives the
exact outlines Flutter draws.

Usage: python -I gen_icons.py <output.rs> [<cache_dir>]
"""
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

BASE = "https://raw.githubusercontent.com/google/material-design-icons/4.0.0/src"
CATEGORIES = [
    "action", "alert", "av", "communication", "content", "device", "editor", "file",
    "hardware", "home", "image", "maps", "navigation", "notification", "places",
    "social", "toggle", "search",
]
FILLED, OUTLINED, ROUND = "materialicons", "materialiconsoutlined", "materialiconsround"

# (Rust const name, icon name, theme)
ICONS = [
    # Primary navigation (outlined when idle, filled when selected).
    ("SPORTS_ESPORTS", "sports_esports", FILLED),
    ("SPORTS_ESPORTS_OUTLINED", "sports_esports", OUTLINED),
    ("DNS", "dns", FILLED),
    ("DNS_OUTLINED", "dns", OUTLINED),
    ("BOOKMARK", "bookmark", ROUND),
    ("BOOKMARK_BORDER", "bookmark_border", ROUND),
    ("SETTINGS", "settings", FILLED),
    ("SETTINGS_OUTLINED", "settings", OUTLINED),
    # Desktop window controls.
    ("REMOVE", "remove", FILLED),
    ("CROP_SQUARE", "crop_square", FILLED),
    ("FILTER_NONE", "filter_none", FILLED),
    ("CLOSE", "close", FILLED),
    # Create / join pill.
    ("ADD_CIRCLE_OUTLINE", "add_circle_outline", FILLED),
    ("PERSON_ADD_ALT_1_OUTLINED", "person_add_alt_1", OUTLINED),
    # Scenery card.
    ("DOWNLOAD", "download", ROUND),
    # Profile / bookmarks.
    ("PERSON", "person", FILLED),
    ("BOOKMARK_OUTLINE", "bookmark_border", FILLED),
    ("PUSH_PIN", "push_pin", FILLED),
    ("SEARCH", "search", FILLED),
    ("SWAP_VERT", "swap_vert", FILLED),
    ("REFRESH", "refresh", FILLED),
    ("ADD", "add", FILLED),
    ("ARROW_BACK", "arrow_back", FILLED),
    ("MORE_VERT", "more_vert", FILLED),
    # Favorites page（4.0.0 母版没有 bookmark_add，空态用描边书签兑底）。
    ("SEARCH_OFF", "search_off", ROUND),
    # Settings page（window / celebration 无变体目录，用同形状老图标兑底）。
    ("PALETTE_OUTLINED", "palette", OUTLINED),
    ("WEB_ASSET_OUTLINED", "web_asset", OUTLINED),
    ("LOGIN_ROUNDED", "login", ROUND),
    ("SYSTEM_UPDATE_OUTLINED", "system_update", OUTLINED),
    ("SCIENCE_OUTLINED", "science", OUTLINED),
    ("CELEBRATION", "celebration", FILLED),
    ("LINK_OFF_ROUNDED", "link_off", ROUND),
    ("CHEVRON_RIGHT_ROUNDED", "chevron_right", ROUND),
    ("GPP_MAYBE_OUTLINED", "gpp_maybe", OUTLINED),
    ("HUB_OUTLINED", "hub", OUTLINED),
    ("SPEED_OUTLINED", "speed", OUTLINED),
    ("SETTINGS_ETHERNET_OUTLINED", "settings_ethernet", OUTLINED),
    ("INFO_OUTLINE_ROUNDED", "info_outline", ROUND),
    ("POWER_SETTINGS_NEW_OUTLINED", "power_settings_new", OUTLINED),
    ("ADMIN_PANEL_SETTINGS_OUTLINED", "admin_panel_settings", OUTLINED),
    ("PUBLIC_OUTLINED", "public", OUTLINED),
    ("LAN_OUTLINED", "lan", OUTLINED),
]


def fetch(url: str, cache: pathlib.Path) -> str | None:
    if cache.exists():
        return cache.read_text(encoding="utf-8")
    # 8 次重试：raw.githubusercontent 偶发整段 503（数分钟窗口），抖动恢复后
    # 剩余图标会一次性全部成功；4 次重试（约 20s）不够穿过抖动窗口。
    for attempt in range(8):
        try:
            with urllib.request.urlopen(url, timeout=30) as response:
                text = response.read().decode("utf-8")
        except urllib.error.HTTPError as error:
            if error.code == 404:
                return None  # wrong category: keep probing silently
            cause = f"HTTP {error.code}"
        except Exception as error:  # noqa: BLE001 - transient network failure
            cause = type(error).__name__
        else:
            cache.parent.mkdir(parents=True, exist_ok=True)
            cache.write_text(text, encoding="utf-8")
            return text
        print(f"  retry {attempt + 1} {url.rsplit('/', 3)[-3:]} ({cause})")
        time.sleep(2.0 * (attempt + 1))
    return None


def locate(icon: str, theme: str, cache_root: pathlib.Path) -> str | None:
    for category in CATEGORIES:
        text = fetch(f"{BASE}/{category}/{icon}/{theme}/24px.svg", cache_root / category / icon / f"{theme}.svg")
        if text is not None:
            return text
    return None


def path_data(svg: str) -> str:
    parts = []
    for attrs in re.findall(r"<path\b([^>]*)>", svg):
        fill = re.search(r'fill="([^"]*)"', attrs)
        if fill and fill.group(1) == "none":
            continue
        data = re.search(r'\bd="([^"]*)"', attrs)
        if data:
            parts.append(re.sub(r"\s+", " ", data.group(1)).strip())
    return "".join(parts)


def main() -> int:
    output = pathlib.Path(sys.argv[1])
    cache_root = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else output.parent / ".icon-cache"
    lines = [
        "//! Material Icons 轮廓（由 gen_icons.py 生成，勿手改）。",
        "//!",
        "//! 来源：google/material-design-icons@4.0.0 的 24px SVG —— Flutter 的 MaterialIcons",
        "//! 字体与它出自同一份母版，因此路径与 Flutter `Icon(Icons.*)` 所绘完全一致。",
        "//! 常量值为 SVG path data，viewBox 为 `0 0 24 24`，按非零环绕规则填充。",
        "#![allow(dead_code)]",
        "",
        'pub const VIEWBOX: &str = "0 0 24 24";',
        "",
    ]
    missing = []
    for name, icon, theme in ICONS:
        svg = locate(icon, theme, cache_root)
        if svg is None:
            missing.append((name, icon, theme))
            continue
        data = path_data(svg)
        if not data:
            missing.append((name, icon, theme))
            continue
        lines.append(f'pub const {name}: &str = "{data}";')
    lines.append("")
    output.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print(f"wrote {output} ({len(ICONS) - len(missing)}/{len(ICONS)} icons)")
    for item in missing:
        print("MISSING", item)
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
