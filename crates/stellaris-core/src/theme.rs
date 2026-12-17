//! Material 3 设计令牌：种子色 → 色调映射，数值与旧版 `Material3.svelte` 一致。
//! 颜色引擎具体 API 待 `material-color-utilities` 版本确认后接入；
//! 这里先固化不依赖该 crate 的色调表与默认种子常量，供 GPUI 组件使用。

/// 默认展示种子色（Colors.blue）。首次建库实际写入 `0xFFFF5722`（#FF5722）。
pub const DEFAULT_SEED_DISPLAY: u32 = 0xFF2196F3;
/// ThemeSettings 构造默认值；首次持久化写入此值。
pub const DEFAULT_SEED_PERSISTED: u32 = 0xFFFF5722;

/// 亮色主题 surfaceContainer 各档 tone。
pub const LIGHT_TONES: ToneSet = ToneSet {
    lowest: 100,
    low: 96,
    container: 94,
    high: 92,
    highest: 90,
    dim: 87,
    bright: 98,
};

/// 暗色主题 surfaceContainer 各档 tone。
pub const DARK_TONES: ToneSet = ToneSet {
    lowest: 4,
    low: 10,
    container: 12,
    high: 17,
    highest: 21,
    dim: 6,
    bright: 24,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToneSet {
    pub lowest: u8,
    pub low: u8,
    pub container: u8,
    pub high: u8,
    pub highest: u8,
    pub dim: u8,
    pub bright: u8,
}

/// 将 `0xAARRGGBB` 拆成 (r, g, b, a)。
pub fn split_argb(color: u32) -> (u8, u8, u8, u8) {
    (
        ((color >> 16) & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        (color & 0xFF) as u8,
        ((color >> 24) & 0xFF) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_match_flutter() {
        assert_eq!(split_argb(DEFAULT_SEED_DISPLAY), (0x21, 0x96, 0xF3, 0xFF));
        assert_eq!(split_argb(DEFAULT_SEED_PERSISTED), (0xFF, 0x57, 0x22, 0xFF));
    }

    #[test]
    fn tone_tables_match_material3_svelte() {
        assert_eq!(LIGHT_TONES.container, 94);
        assert_eq!(DARK_TONES.container, 12);
        assert_eq!(LIGHT_TONES.bright, 98);
        assert_eq!(DARK_TONES.highest, 21);
    }
}
