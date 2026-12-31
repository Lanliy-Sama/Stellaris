//! 离线样例数据：CI 截图与无网环境使用（对应上游 STELLARIS_SAMPLE_* 的
//! 确定性口径，保证截图断言可复现）。

use crate::models::{Bookmark, PeerEndpoint, RoomInvitePayload, ServerEntry};
use crate::state::{ActiveRoomSession, RoomMember};

/// 三台样例服务器：开 / 开 / 关，覆盖 M3 开关两种状态与状态条色。
pub fn sample_servers() -> Vec<ServerEntry> {
    vec![
        ServerEntry {
            id: 1,
            name: "华东 · 杭州 01".into(),
            address: "tcp://cn-east-01.stellaris.example:29600".into(),
            enabled: true,
            latency_ms: Some(42),
            status: 1,
        },
        ServerEntry {
            id: 2,
            name: "华南 · 广州 02".into(),
            address: "tcp://cn-south-02.stellaris.example:29600".into(),
            enabled: true,
            latency_ms: Some(128),
            status: 1,
        },
        ServerEntry {
            id: 3,
            name: "北美 · 弗吉尼亚".into(),
            address: "tcp://us-east-1.stellaris.example:29600".into(),
            enabled: false,
            latency_ms: None,
            status: 0,
        },
    ]
}

/// 三条样例收藏：第一条置顶，覆盖网格卡与置顶徽章。
pub fn sample_bookmarks() -> Vec<Bookmark> {
    let mut payload = RoomInvitePayload::default();
    payload.game_id = "stardew".into();
    payload.game_name = "星露谷物语".into();
    payload.network_name = "valley-01".into();
    payload.peers = vec![PeerEndpoint {
        uri: "udp://valley-01.stellaris.example:29601".into(),
    }];
    let pinned = Bookmark::new(1, "周末农场局".into(), payload);

    let mut payload2 = RoomInvitePayload::default();
    payload2.game_id = "palworld".into();
    payload2.game_name = "幻兽帕鲁".into();
    payload2.network_name = "pal-club".into();
    payload2.peers = vec![PeerEndpoint {
        uri: "udp://pal-club.stellaris.example:29602".into(),
    }];
    let b2 = Bookmark::new(2, "帕鲁夜班".into(), payload2);

    let mut payload3 = RoomInvitePayload::default();
    payload3.game_id = "terraria".into();
    payload3.game_name = "泰拉瑞亚".into();
    payload3.network_name = "terraria-n7".into();
    payload3.peers = vec![PeerEndpoint {
        uri: "udp://terraria-n7.stellaris.example:29603".into(),
    }];
    let mut b3 = Bookmark::new(3, "肉山冲刺".into(), payload3);
    b3.saved_at += 5;

    vec![pinned, b2, b3]
}

/// 一条已连接房间 + 四名成员（含自己），覆盖成员列表排版。
pub fn sample_session() -> (ActiveRoomSession, Vec<RoomMember>) {
    let mut session = ActiveRoomSession::default();
    session.game_id = "stardew".into();
    session.game_name = "星露谷物语".into();
    session.display_name = Some("周末农场局".into());
    session.network_name = "valley-01".into();
    session.short_code = Some("STEL-9K2M".into());

    let members = vec![
        RoomMember {
            name: "我".into(),
            virtual_ip: "26.26.26.1".into(),
            latency_ms: Some(12),
            is_self: true,
            avatar_seed: 7,
        },
        RoomMember {
            name: "阿岚".into(),
            virtual_ip: "26.26.26.2".into(),
            latency_ms: Some(35),
            is_self: false,
            avatar_seed: 3,
        },
        RoomMember {
            name: "Kuro".into(),
            virtual_ip: "26.26.26.3".into(),
            latency_ms: Some(88),
            is_self: false,
            avatar_seed: 11,
        },
        RoomMember {
            name: "茶茶".into(),
            virtual_ip: "26.26.26.4".into(),
            latency_ms: Some(210),
            is_self: false,
            avatar_seed: 5,
        },
    ];
    (session, members)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_deterministic() {
        let a = sample_servers();
        let b = sample_servers();
        assert_eq!(a, b);
        assert_eq!(sample_bookmarks().len(), 3);
        let (session, members) = sample_session();
        assert_eq!(session.short_code.as_deref(), Some("STEL-9K2M"));
        assert_eq!(members.len(), 4);
    }
}
