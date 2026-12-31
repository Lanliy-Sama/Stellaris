//! 内置节日清单与日期解析（上游 `lib/data/models/festival.dart` +
//! `lib/utils/festival_calendar.dart` 一比一移植）。
//!
//! 农历换算使用纯 Rust 的 `lunar-lite`（与上游 Dart `lunar` 同源的公历↔农历
//! 与节气算法）。判定窗口为当天 00:00–23:59：
//! - 公历固定节日直接比对月日；
//! - 春节 / 元宵 / 端午 / 七夕 / 中秋按农历换算，闰月不重复触发；
//! - 清明按节气判定；
//! - 母亲节、父亲节、感恩节按浮动规则计算。

use lunar_lite::{solar_term_on, solar_to_lunar, LunarDate, SolarDate};

/// 节日日期规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FestivalDateRule {
    /// 固定公历月日。
    Solar,
    /// 农历月日（闰月不重复触发）。
    Lunar,
    /// 公历某月第 n 个星期几（如母亲节、感恩节）。
    NthWeekday,
    /// 农历腊月最后一天（除夕，廿九或三十）。
    LunarEve,
    /// 二十四节气中的某一天（如清明）。
    SolarTerm,
}

/// 节日氛围粒子类型，首页风景卡据此选择叠绘的粒子形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FestivalMood {
    None,
    Snow,
    Petal,
    Lantern,
    Heart,
    Confetti,
    Moon,
    Pumpkin,
    Leaf,
    Drizzle,
}

/// 节日图标（GPUI 端解析为 Material Symbols 字形）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FestivalIcon {
    AutoAwesome,
    Celebration,
    Light,
    Lightbulb,
    Favorite,
    LocalFlorist,
    SentimentVerySatisfied,
    Grass,
    Handyman,
    Spa,
    Toys,
    DirectionsBoat,
    Shield,
    FavoriteBorder,
    School,
    NightsStay,
    Flag,
    DarkMode,
    VolunteerActivism,
    CardGiftcard,
    Park,
}

impl FestivalIcon {
    /// Material Symbols 图标名（与上游 `Festival.icon` 的字符串名一致，UI 侧解析为码点）。
    pub fn name(self) -> &'static str {
        match self {
            FestivalIcon::AutoAwesome => "auto_awesome",
            FestivalIcon::Celebration => "celebration",
            FestivalIcon::Light => "light",
            FestivalIcon::Lightbulb => "lightbulb",
            FestivalIcon::Favorite => "favorite",
            FestivalIcon::LocalFlorist => "local_florist",
            FestivalIcon::SentimentVerySatisfied => "sentiment_very_satisfied",
            FestivalIcon::Grass => "grass",
            FestivalIcon::Handyman => "handyman",
            FestivalIcon::Spa => "spa",
            FestivalIcon::Toys => "toys",
            FestivalIcon::DirectionsBoat => "directions_boat",
            FestivalIcon::Shield => "shield",
            FestivalIcon::FavoriteBorder => "favorite_border",
            FestivalIcon::School => "school",
            FestivalIcon::NightsStay => "nights_stay",
            FestivalIcon::Flag => "flag",
            FestivalIcon::DarkMode => "dark_mode",
            FestivalIcon::VolunteerActivism => "volunteer_activism",
            FestivalIcon::CardGiftcard => "card_giftcard",
            FestivalIcon::Park => "park",
        }
    }
}

/// 单个节日彩蛋的静态定义：文案、图标、主题色与日期规则。
#[derive(Debug, Clone, Copy)]
pub struct Festival {
    /// 稳定标识。
    pub id: &'static str,
    /// 节日名，作为徽标文字。
    pub name: &'static str,
    /// 问候词条；`{name}` 会替换成用户昵称。
    pub greetings: &'static [&'static str],
    pub icon: FestivalIcon,
    /// 节日主题色（sRGB），粒子与徽标按该色着色。
    pub color: (u8, u8, u8),
    pub rule: FestivalDateRule,
    /// 公历或农历月份。
    pub month: u8,
    /// 公历或农历日。
    pub day: u8,
    /// `NthWeekday` 使用的星期几（1=周一 … 7=周日）。
    pub weekday: u8,
    /// `NthWeekday` 使用的第几个。
    pub nth: u8,
    /// `SolarTerm` 使用的节气名。
    pub term: &'static str,
    pub mood: FestivalMood,
    /// 同日多节日的展示优先级，数值大者胜出。
    pub priority: i32,
}

const fn base(
    id: &'static str,
    name: &'static str,
    greetings: &'static [&'static str],
    icon: FestivalIcon,
    color: (u8, u8, u8),
    rule: FestivalDateRule,
    mood: FestivalMood,
    priority: i32,
) -> Festival {
    Festival {
        id,
        name,
        greetings,
        icon,
        color,
        rule,
        month: 0,
        day: 0,
        weekday: 1,
        nth: 1,
        term: "",
        mood,
        priority,
    }
}

impl Festival {
    /// 当天问候语：按日期确定性选取一条，同一天多次构建结果一致。
    ///
    /// `name` 用于替换文案中的 `{name}` 占位符；为空时退回「你」。
    pub fn greeting_for(&self, year: i32, month: u8, day: u8, name: &str) -> String {
        if self.greetings.is_empty() {
            return String::new();
        }
        let seed = hash_of(self.id) as i64 + year as i64 * 372 + month as i64 * 31 + day as i64;
        let picked = self.greetings[(seed as usize) % self.greetings.len()];
        picked.replace("{name}", if name.is_empty() { "你" } else { name })
    }
}

fn hash_of(value: &str) -> u32 {
    let mut hash: u32 = 17;
    for unit in value.encode_utf16() {
        hash = (hash.wrapping_mul(31).wrapping_add(unit as u32)) & 0x7FFF_FFFF;
    }
    hash
}

/// 返回 `date` 当天命中的节日（同日命中多个时取 priority 最大者）。
pub fn resolve_festival(year: i32, month: u8, day: u8) -> Option<&'static Festival> {
    FESTIVALS
        .iter()
        .filter(|f| matches_festival(f, year, month, day))
        .max_by_key(|f| f.priority)
}

fn matches_festival(f: &Festival, year: i32, month: u8, day: u8) -> bool {
    match f.rule {
        FestivalDateRule::Solar => month == f.month && day == f.day,
        FestivalDateRule::Lunar => {
            matches!(
                solar_to_lunar(SolarDate { year, month, day }),
                Ok(LunarDate { month, day: lday, is_leap_month: false, .. })
                    if month == f.month && lday == f.day
            )
        }
        FestivalDateRule::NthWeekday => {
            let weekday = weekday_of(year, month, day);
            month == f.month && weekday == f.weekday && (day as i32 - 1) / 7 + 1 == f.nth as i32
        }
        FestivalDateRule::LunarEve => {
            // 次日为农历正月初一，则当天为除夕（廿九或三十皆可）。
            match next_day(year, month, day) {
                Some((y, m, d)) => matches!(
                    solar_to_lunar(SolarDate { year: y, month: m, day: d }),
                    Ok(LunarDate { month: 1, day: 1, is_leap_month: false, .. })
                ),
                None => false,
            }
        }
        FestivalDateRule::SolarTerm => {
            matches!(
                solar_term_on(SolarDate { year, month, day }),
                Ok(Some(term)) if term.chinese_name() == f.term
            )
        }
    }
}

/// 星期几（1=周一 … 7=周日），与 upstream `DateTime.weekday` 一致。
pub fn weekday_of(year: i32, month: u8, day: u8) -> u8 {
    // Sakamoto 算法：先算 0=周日 … 6=周六，再转为 1=周一 … 7=周日。
    let y = if month < 3 { year - 1 } else { year };
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][month as usize - 1];
    let wd = (y + y / 4 - y / 100 + y / 400 + t + day as i32) % 7;
    if wd == 0 { 7 } else { wd as u8 }
}

/// 今天的 `(year, month, day)`（上游 `DateTime.now()`；本实现取 UTC 日期，
/// 结果可被 `STELLARIS_TODAY=YYYY-MM-DD` 覆盖以便 CI 截图复现节日场景）。
pub fn today_ymd() -> (i32, u8, u8) {
    if let Ok(s) = std::env::var("STELLARIS_TODAY") {
        let parts: Vec<&str> = s.trim().split('-').collect();
        if parts.len() == 3 {
            if let (Ok(y), Ok(m), Ok(d)) = (parts[0].parse(), parts[1].parse(), parts[2].parse()) {
                return (y, m, d);
            }
        }
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_days(secs.div_euclid(86_400))
}

/// `days since epoch` → 公历 `(year, month, day)`（Howard Hinnant 的 civil_from_days）。
pub fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let mp_u8 = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    (
        if mp_u8 <= 2 { (y + 1) as i32 } else { y as i32 },
        mp_u8,
        d,
    )
}

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn next_day(year: i32, month: u8, day: u8) -> Option<(i32, u8, u8)> {
    if day < days_in_month(year, month) {
        return Some((year, month, day + 1));
    }
    if month < 12 {
        return Some((year, month + 1, 1));
    }
    Some((year + 1, 1, 1))
}

/// 全部彩蛋节日（与上游 `FestivalCalendar.festivals` 同序同参）。
pub static FESTIVALS: &[Festival] = &[
    Festival {
        month: 1,
        day: 1,
        ..base(
            "spring_festival",
            "春节",
            &[
                "新春快乐，{name}，事事顺遂。",
                "爆竹声里，等你上线。",
                "年夜饭吃完，房间还留着位置。",
                "新的一年，愿你和队友都不掉线。",
            ],
            FestivalIcon::Celebration,
            (0xC8, 0x34, 0x2E),
            FestivalDateRule::Lunar,
            FestivalMood::Lantern,
            100,
        )
    },
    base(
        "lunar_new_year_eve",
        "除夕",
        &[
            "守岁中，今晚连线不断。",
            "除夕夜，先把这局打完。",
            "灯火通明，等你进房。",
            "{name}，旧年的最后一晚，也要热热闹闹。",
        ],
        FestivalIcon::Light,
        (0xD9, 0x55, 0x3F),
        FestivalDateRule::LunarEve,
        FestivalMood::Lantern,
        100,
    ),
    Festival {
        month: 8,
        day: 15,
        ..base(
            "mid_autumn",
            "中秋节",
            &[
                "月圆人圆，连线也圆。",
                "今晚的月亮，适合和队友一起看。",
                "月饼分你一半，房间留你一位。",
                "千里共婵娟，{name} 的延迟别太高。",
            ],
            FestivalIcon::NightsStay,
            (0xD9, 0x99, 0x3C),
            FestivalDateRule::Lunar,
            FestivalMood::Moon,
            98,
        )
    },
    Festival {
        month: 1,
        day: 1,
        ..base(
            "new_year",
            "元旦",
            &[
                "新年好，{name}，愿今年第一局就顺。",
                "新的 365 天，从一次顺利连线开始。",
                "去年的坑，今年不踩了。",
                "新年第一件事，把想见的人拉进同一个房间。",
            ],
            FestivalIcon::AutoAwesome,
            (0xD9, 0xA4, 0x41),
            FestivalDateRule::Solar,
            FestivalMood::Confetti,
            80,
        )
    },
    Festival {
        month: 12,
        day: 25,
        ..base(
            "christmas",
            "圣诞节",
            &[
                "圣诞快乐，礼物在下一局。",
                "袜子挂好了吗？我先挂了个房间号。",
                "驯鹿今晚很忙，队友今晚很闲。",
                "{name}，下雪了，愿你被温柔包围。",
            ],
            FestivalIcon::Park,
            (0x3E, 0x8E, 0x5A),
            FestivalDateRule::Solar,
            FestivalMood::Snow,
            75,
        )
    },
    Festival {
        month: 12,
        day: 24,
        ..base(
            "christmas_eve",
            "平安夜",
            &[
                "平安夜，愿连接常伴。",
                "苹果记得吃，队友记得等。",
                "铃儿响，愿今夜无风无浪。",
                "愿 {name} 和在意的人，都平平安安。",
            ],
            FestivalIcon::CardGiftcard,
            (0x4E, 0x8C, 0x6A),
            FestivalDateRule::Solar,
            FestivalMood::Snow,
            65,
        )
    },
    Festival {
        month: 1,
        day: 15,
        ..base(
            "lantern_festival",
            "元宵节",
            &[
                "花好月圆，灯火可亲。",
                "猜个灯谜，还是先开一局，{name}？",
                "汤圆要甜，队伍要齐。",
                "月亮很圆，房间也快满了。",
            ],
            FestivalIcon::Lightbulb,
            (0xE0, 0x81, 0x3C),
            FestivalDateRule::Lunar,
            FestivalMood::Lantern,
            95,
        )
    },
    Festival {
        month: 2,
        day: 14,
        ..base(
            "valentine",
            "情人节",
            &[
                "有情人终成队友。",
                "今天适合双排。",
                "玫瑰会枯，靠谱的队友不会。",
                "愿 {name} 喜欢的人，也刚好在线。",
            ],
            FestivalIcon::Favorite,
            (0xD9, 0x62, 0x7F),
            FestivalDateRule::Solar,
            FestivalMood::Heart,
            60,
        )
    },
    Festival {
        month: 7,
        day: 7,
        ..base(
            "qixi",
            "七夕",
            &[
                "银河不远，队友就在身边。",
                "今晚的鹊桥，通向你的房间。",
                "牛郎织女一年一见，你们随时能连。",
                "愿 {name} 喜欢的人，也在等你上线。",
            ],
            FestivalIcon::FavoriteBorder,
            (0x9A, 0x6F, 0xB8),
            FestivalDateRule::Lunar,
            FestivalMood::Heart,
            85,
        )
    },
    Festival {
        month: 10,
        day: 1,
        ..base(
            "national_day",
            "国庆节",
            &[
                "与国同庆，假期愉快。",
                "七天假期，先从一局开始。",
                "山河无恙，人间皆安。",
                "出门看人海，不如在家开黑，{name}。",
            ],
            FestivalIcon::Flag,
            (0xC9, 0x3B, 0x33),
            FestivalDateRule::Solar,
            FestivalMood::Confetti,
            70,
        )
    },
    Festival {
        month: 5,
        day: 5,
        ..base(
            "dragon_boat",
            "端午节",
            &[
                "端午安康，粽有好事。",
                "甜粽咸粽，先站个队。",
                "龙舟划得快，不如你上线快。",
                "艾草挂门上，好运挂在 {name} 身上。",
            ],
            FestivalIcon::DirectionsBoat,
            (0x4E, 0x8B, 0x5E),
            FestivalDateRule::Lunar,
            FestivalMood::Leaf,
            90,
        )
    },
    Festival {
        month: 6,
        day: 1,
        ..base(
            "childrens_day",
            "儿童节",
            &[
                "今天允许你幼稚一点。",
                "小时候的快乐很简单，现在也是。",
                "谁还不是个孩子，先玩一局再说。",
                "{name}，愿你心里那个小孩，一直没长大。",
            ],
            FestivalIcon::Toys,
            (0x4F, 0xA3, 0xC7),
            FestivalDateRule::Solar,
            FestivalMood::Confetti,
            60,
        )
    },
    Festival {
        month: 3,
        day: 8,
        ..base(
            "womens_day",
            "妇女节",
            &[
                "致敬每一位了不起的她。",
                "今天把键盘让给她，{name}。",
                "愿她被世界温柔以待，也被人稳稳接住。",
                "她可以是任何样子，包括带队 carry。",
            ],
            FestivalIcon::LocalFlorist,
            (0xC8, 0x7B, 0xA0),
            FestivalDateRule::Solar,
            FestivalMood::Petal,
            50,
        )
    },
    Festival {
        month: 5,
        day: 1,
        ..base(
            "labour_day",
            "劳动节",
            &[
                "劳动光荣，开黑也光荣。",
                "假期第一天，先睡到自然醒。",
                "今天不卷，今天只开黑。",
                "五天假期，够打通一个存档，{name}。",
            ],
            FestivalIcon::Handyman,
            (0xC0, 0x6A, 0x3E),
            FestivalDateRule::Solar,
            FestivalMood::Confetti,
            60,
        )
    },
    Festival {
        month: 9,
        day: 10,
        ..base(
            "teachers_day",
            "教师节",
            &[
                "谢谢每一位引路的人。",
                "今天给老师发条消息吧。",
                "那些讲过的题，后来都成了路。",
                "{name}，黑板擦掉了公式，擦不掉感谢。",
            ],
            FestivalIcon::School,
            (0xB0, 0x8A, 0x4A),
            FestivalDateRule::Solar,
            FestivalMood::Petal,
            50,
        )
    },
    Festival {
        month: 5,
        weekday: 7,
        nth: 2,
        ..base(
            "mothers_day",
            "母亲节",
            &[
                "愿妈妈永远年轻。",
                "今天记得给妈妈打个电话，{name}。",
                "她把最好的都给了你，今天换你陪陪她。",
                "妈妈的爱，从不需要加载。",
            ],
            FestivalIcon::Spa,
            (0xD4, 0x7A, 0x96),
            FestivalDateRule::NthWeekday,
            FestivalMood::Petal,
            55,
        )
    },
    Festival {
        month: 6,
        weekday: 7,
        nth: 3,
        ..base(
            "fathers_day",
            "父亲节",
            &[
                "父爱如山，今天给家里打个电话。",
                "和爸爸开一局，他可能会很认真。",
                "他从不说累，但今天可以歇一歇。",
                "{name}，小时候他带你玩，现在换你带他。",
            ],
            FestivalIcon::Shield,
            (0x5C, 0x7A, 0x99),
            FestivalDateRule::NthWeekday,
            FestivalMood::None,
            55,
        )
    },
    Festival {
        month: 11,
        weekday: 4,
        nth: 4,
        ..base(
            "thanksgiving",
            "感恩节",
            &[
                "感谢一起开黑的每个夜晚。",
                "谢谢你一直都在。",
                "想感谢的人很多，先感谢没坑我的你。",
                "{name}，火鸡可以不烤，感谢要说出口。",
            ],
            FestivalIcon::VolunteerActivism,
            (0xB4, 0x77, 0x3C),
            FestivalDateRule::NthWeekday,
            FestivalMood::Leaf,
            55,
        )
    },
    Festival {
        term: "清明",
        ..base(
            "qingming",
            "清明",
            &[
                "清明时节，踏青也念故人。",
                "天气很好，记得出门走走。",
                "春草又生，故人常念。",
                "{name}，把思念放在心里，把今天过好。",
            ],
            FestivalIcon::Grass,
            (0x6F, 0x9C, 0x8A),
            FestivalDateRule::SolarTerm,
            FestivalMood::Drizzle,
            55,
        )
    },
    Festival {
        month: 4,
        day: 1,
        ..base(
            "april_fools",
            "愚人节",
            &[
                "今天说的话，只信一半。",
                "说好带你飞，可能是玩笑。",
                "别信「最后一把」这四个字。",
                "愚人节快乐，{name}，骗你是小狗。",
            ],
            FestivalIcon::SentimentVerySatisfied,
            (0x8C, 0x7B, 0xB8),
            FestivalDateRule::Solar,
            FestivalMood::None,
            50,
        )
    },
    Festival {
        month: 10,
        day: 31,
        ..base(
            "halloween",
            "万圣夜",
            &[
                "不给糖，就来一局。",
                "今晚的鬼，都不如你的操作吓人。",
                "南瓜灯亮着，房间给你留着。",
                "{name}，化个妆，来吓队友一跳。",
            ],
            FestivalIcon::DarkMode,
            (0xD9, 0x77, 0x2E),
            FestivalDateRule::Solar,
            FestivalMood::Pumpkin,
            60,
        )
    },
    Festival {
        month: 12,
        day: 31,
        ..base(
            "new_year_eve",
            "跨年",
            &[
                "旧年最后一局，明年接着连。",
                "倒计时结束前，再开一局？",
                "今年最后一晚，愿所有连接都不掉线。",
                "{name}，把遗憾留在旧年，把队友带进新年。",
            ],
            FestivalIcon::Celebration,
            (0xD9, 0xA4, 0x41),
            FestivalDateRule::Solar,
            FestivalMood::Confetti,
            70,
        )
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_from_days_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1)); // 2024-01-01
        assert_eq!(civil_from_days(20_819), (2027, 1, 1)); // 2027-01-01
    }

    #[test]
    fn solar_fixed_dates() {
        let f = resolve_festival(2026, 1, 1).unwrap();
        assert_eq!(f.id, "new_year"); // 元旦（priority 80）压过春节之外的同日
        let f = resolve_festival(2026, 12, 25).unwrap();
        assert_eq!(f.id, "christmas");
    }

    #[test]
    fn lunar_spring_festival_2026() {
        // 2026-02-17 为农历正月初一。
        let f = resolve_festival(2026, 2, 17).unwrap();
        assert_eq!(f.id, "spring_festival");
        // 除夕：2026-02-16。
        let f = resolve_festival(2026, 2, 16).unwrap();
        assert_eq!(f.id, "lunar_new_year_eve");
    }

    #[test]
    fn mid_autumn_2025() {
        // 2025-10-06 为农历八月十五。
        let f = resolve_festival(2025, 10, 6).unwrap();
        assert_eq!(f.id, "mid_autumn");
    }

    #[test]
    fn qingming_2025_is_solar_term() {
        // 2025 清明 = 4 月 4 日。
        let f = resolve_festival(2025, 4, 4).unwrap();
        assert_eq!(f.id, "qingming");
    }

    #[test]
    fn floating_dates() {
        // 2026-05 的第二个周日 = 5 月 10 日 → 母亲节。
        let f = resolve_festival(2026, 5, 10).unwrap();
        assert_eq!(f.id, "mothers_day");
        // 2026-11 的第四个周四 = 11 月 26 日 → 感恩节。
        let f = resolve_festival(2026, 11, 26).unwrap();
        assert_eq!(f.id, "thanksgiving");
    }

    #[test]
    fn weekday_matches_known_dates() {
        assert_eq!(weekday_of(2026, 1, 1), 4); // 2026-01-01 周四
        assert_eq!(weekday_of(2026, 12, 27), 7); // 2026-12-27 周日
    }

    #[test]
    fn greeting_deterministic() {
        let a = resolve_festival(2026, 1, 1).unwrap().greeting_for(2026, 1, 1, "小明");
        let b = resolve_festival(2026, 1, 1).unwrap().greeting_for(2026, 1, 1, "小明");
        assert_eq!(a, b);
    }
}
