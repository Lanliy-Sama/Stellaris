//! 网络测速领域（上游 `SpeedTestPhase` / `SpeedTestSample` / `SpeedTestResult` /
//! `SpeedTestNode` / `SpeedTestState`，以及 `speed_test_page.dart` 的坐标轴刻度算法）。
//!
//! 真实探测（TCP/HTTP 到 `dlcv2.cnspeedtest.cn` 节点）属于网络层，与 EasyTier
//! 同属后续接入范围；这里把 UI 渲染所需的全部状态与纯函数（节点标签、地区
//! 匹配、刻度选取、平滑曲线控制点）一比一移植并配测试。

use std::time::Duration;

/// 测速阶段（上游 `SpeedTestPhase`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedTestPhase {
    Latency,
    Download,
    Upload,
}

/// 一个实时采样点（上游 `SpeedTestSample`）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedTestSample {
    pub phase: SpeedTestPhase,
    pub elapsed: Duration,
    pub mbps: f64,
}

/// 测速结果（上游 `SpeedTestResult`）。
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedTestResult {
    pub ok: bool,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub download_latency_ms: Option<f64>,
    pub upload_latency_ms: Option<f64>,
    pub loss_rate: Option<f64>,
    pub error: Option<String>,
}

impl SpeedTestResult {
    pub fn success(
        download_mbps: f64,
        upload_mbps: f64,
        download_latency_ms: Option<f64>,
        upload_latency_ms: Option<f64>,
        loss_rate: Option<f64>,
    ) -> Self {
        Self {
            ok: true,
            download_mbps,
            upload_mbps,
            download_latency_ms,
            upload_latency_ms,
            loss_rate,
            error: None,
        }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            download_mbps: 0.0,
            upload_mbps: 0.0,
            download_latency_ms: None,
            upload_latency_ms: None,
            loss_rate: None,
            error: Some(message.into()),
        }
    }
}

/// 测速节点（上游 `SpeedTestNode`）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SpeedTestNode {
    pub ip: String,
    pub port: String,
    pub name: String,
    pub province: String,
    pub city: String,
    pub operator: String,
}

impl SpeedTestNode {
    /// 默认端口（上游 `kSpeedTestDefaultPort = 65499`）。
    pub const DEFAULT_PORT: &'static str = "65499";

    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.ip, self.port)
    }

    /// 展示名：name → regionLabel → 「测速节点」。
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let region = self.region_label();
        if !region.is_empty() {
            return region;
        }
        "测速节点".to_string()
    }

    /// 地区标签：`operator · province city`（上游 `regionLabel`）。
    pub fn region_label(&self) -> String {
        let region = if self.province.is_empty() {
            self.city.clone()
        } else if self.city.is_empty() || self.city == self.province {
            self.province.clone()
        } else {
            format!("{}{}", self.province, self.city)
        };
        if self.operator.is_empty() {
            return region;
        }
        if region.is_empty() {
            return self.operator.clone();
        }
        format!("{} · {}", self.operator, region)
    }

    /// 从远程配置项解析（上游 `tryParse`：hostip / port / hostname / pname / location / oper）。
    pub fn from_config(
        hostip: &str,
        port: &str,
        hostname: &str,
        pname: &str,
        location: &str,
        oper: &str,
    ) -> Option<Self> {
        let ip = hostip.trim();
        if ip.is_empty() {
            return None;
        }
        let port = port.trim();
        Some(Self {
            ip: ip.to_string(),
            port: if port.is_empty() {
                Self::DEFAULT_PORT.to_string()
            } else {
                port.to_string()
            },
            name: hostname.trim().to_string(),
            province: pname.trim().to_string(),
            city: location.trim().to_string(),
            operator: oper.trim().to_string(),
        })
    }

    fn matches(value: &str, wanted: &str) -> bool {
        if value.is_empty() || wanted.is_empty() {
            return false;
        }
        value.contains(wanted) || wanted.contains(value)
    }
}

/// 测速页面状态（上游 `SpeedTestState` 的信号并集）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpeedTestState {
    pub nodes: Vec<SpeedTestNode>,
    pub loading: bool,
    pub error: Option<String>,
    pub selected: Option<SpeedTestNode>,
    pub running: bool,
    pub phase: Option<SpeedTestPhase>,
    pub result: Option<SpeedTestResult>,
    pub result_from_history: bool,
    pub samples: Vec<SpeedTestSample>,
    pub live_download_latency_ms: Option<f64>,
    pub live_upload_latency_ms: Option<f64>,
    defaults_applied: bool,
}

impl SpeedTestState {
    /// 节点表就绪后保证有选中项（上游 `_ensureSelection`）。
    pub fn ensure_selection(&mut self) {
        if let Some(cur) = &self.selected {
            if self.nodes.iter().any(|n| n.endpoint() == cur.endpoint()) {
                return;
            }
        }
        self.selected = self.nodes.first().cloned();
    }

    /// 按本地省份 / ISP 选默认节点（上游 `applyLocalDefaults`，仅首次生效）。
    pub fn apply_local_defaults(&mut self, local_province: &str, local_isp: &str) {
        if self.defaults_applied || self.nodes.is_empty() {
            return;
        }
        if local_province.is_empty() && local_isp.is_empty() {
            return;
        }
        self.defaults_applied = true;
        self.selected = self
            .match_by_location(local_province, local_isp)
            .or_else(|| self.nodes.first().cloned());
    }

    pub fn select_node(&mut self, node: SpeedTestNode) {
        self.defaults_applied = true;
        self.selected = Some(node);
    }

    /// 同省同运营商 > 同运营商 > 同省（上游 `_matchByLocation`）。
    pub fn match_by_location(&self, province: &str, isp: &str) -> Option<SpeedTestNode> {
        let mut same_operator: Option<&SpeedTestNode> = None;
        let mut same_province: Option<&SpeedTestNode> = None;
        for node in &self.nodes {
            let location_hit = SpeedTestNode::matches(&node.province, province);
            let operator_hit = SpeedTestNode::matches(&node.operator, isp);
            if location_hit && operator_hit {
                return Some(node.clone());
            }
            if operator_hit && same_operator.is_none() {
                same_operator = Some(node);
            }
            if location_hit && same_province.is_none() {
                same_province = Some(node);
            }
        }
        same_operator.or(same_province).cloned()
    }

    /// 开始测速（上游 `startTest` 的状态重置部分）。
    pub fn begin_test(&mut self) {
        if self.selected.is_none() || self.running {
            return;
        }
        self.running = true;
        self.result_from_history = false;
        self.result = None;
        self.samples.clear();
        self.live_download_latency_ms = None;
        self.live_upload_latency_ms = None;
        self.phase = Some(SpeedTestPhase::Latency);
    }

    pub fn push_sample(&mut self, phase: SpeedTestPhase, elapsed: Duration, mbps: f64) {
        self.samples.push(SpeedTestSample { phase, elapsed, mbps });
    }

    pub fn finish(&mut self, result: SpeedTestResult) {
        self.result = Some(result);
        self.running = false;
        self.phase = None;
    }

    /// 某阶段的最新采样值（上游 `_latestOf`）。
    pub fn latest_of(&self, phase: SpeedTestPhase) -> Option<f64> {
        self.samples
            .iter()
            .rev()
            .find(|s| s.phase == phase)
            .map(|s| s.mbps)
    }
}

/// 纵轴刻度候选（上游 `_axisMaxMbps` 的档位表）。
pub const AXIS_MBPS_STEPS: [f64; 15] = [
    4.0, 8.0, 20.0, 40.0, 60.0, 80.0, 100.0, 200.0, 400.0, 600.0, 800.0, 1000.0, 2000.0, 4000.0,
    10000.0,
];

/// 横轴刻度候选（上游 `_axisMaxSeconds` 的档位表）。
pub const AXIS_SECONDS_STEPS: [f64; 11] = [
    4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0, 40.0, 60.0, 80.0, 120.0,
];

/// 从档位表里取第一个 ≥ value 的值，否则向上取到 4 的倍数（上游 `_pickAxis`）。
pub fn pick_axis(value: f64, steps: &[f64]) -> f64 {
    for step in steps {
        if *step >= value {
            return *step;
        }
    }
    (value / 4.0).ceil() * 4.0
}

/// 纵轴最大值（无采样 → 100）。
pub fn axis_max_mbps(samples: &[SpeedTestSample]) -> f64 {
    let Some(peak) = samples.iter().map(|s| s.mbps).fold(None::<f64>, |acc, v| Some(match acc {
        Some(a) if a >= v => a,
        _ => v,
    })) else {
        return 100.0;
    };
    if peak <= 0.0 {
        return 100.0;
    }
    pick_axis(peak, &AXIS_MBPS_STEPS)
}

/// 横轴最大秒数（无采样 → 12）。
pub fn axis_max_seconds(samples: &[SpeedTestSample]) -> f64 {
    let Some(seconds) = samples
        .iter()
        .map(|s| s.elapsed.as_secs_f64())
        .fold(None::<f64>, |acc, v| Some(match acc {
            Some(a) if a >= v => a,
            _ => v,
        }))
    else {
        return 12.0;
    };
    pick_axis(seconds, &AXIS_SECONDS_STEPS)
}

/// 刻度文字格式（上游 `_formatTick`：≥100 取整；整数取整；否则一位小数）。
pub fn format_tick(value: f64) -> String {
    if value >= 100.0 {
        return format!("{}", value.round());
    }
    if (value - value.round()).abs() < f64::EPSILON {
        return format!("{}", value.round());
    }
    format!("{:.1}", value)
}

/// 阶段文案（上游 `_phaseLabel`）。
pub fn phase_label(phase: Option<SpeedTestPhase>) -> &'static str {
    match phase {
        Some(SpeedTestPhase::Latency) => "延迟探测中",
        Some(SpeedTestPhase::Download) => "下行测速中",
        Some(SpeedTestPhase::Upload) => "上行测速中",
        None => "就绪",
    }
}

/// 二维点（图表坐标，像素）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartPoint {
    pub x: f32,
    pub y: f32,
}

/// 三次贝塞尔段（图表平滑曲线的一段）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicSegment {
    pub p0: ChartPoint,
    pub c1: ChartPoint,
    pub c2: ChartPoint,
    pub p1: ChartPoint,
}

/// 把点序列转成平滑曲线：每段以中点 x 为控制点（上游 `_smoothPath`）。
pub fn smooth_segments(points: &[ChartPoint]) -> Vec<CubicSegment> {
    let mut out = Vec::new();
    if points.len() < 2 {
        return out;
    }
    for i in 0..points.len() - 1 {
        let cur = points[i];
        let next = points[i + 1];
        let mid_x = (cur.x + next.x) / 2.0;
        out.push(CubicSegment {
            p0: cur,
            c1: ChartPoint { x: mid_x, y: cur.y },
            c2: ChartPoint { x: mid_x, y: next.y },
            p1: next,
        });
    }
    out
}

/// 把某阶段的采样映射到绘图区坐标（上游 `_paintSeries` 的点计算）。
pub fn series_points(
    samples: &[SpeedTestSample],
    phase: SpeedTestPhase,
    plot_left: f32,
    plot_top: f32,
    plot_w: f32,
    plot_h: f32,
    max_mbps: f64,
    max_seconds: f64,
) -> Vec<ChartPoint> {
    let mut pts = Vec::new();
    for s in samples.iter().filter(|s| s.phase == phase) {
        if max_mbps <= 0.0 || max_seconds <= 0.0 {
            continue;
        }
        let seconds = s.elapsed.as_secs_f64();
        let rx = (seconds / max_seconds).clamp(0.0, 1.0) as f32;
        let ry = (s.mbps / max_mbps).clamp(0.0, 1.0) as f32;
        pts.push(ChartPoint {
            x: plot_left + plot_w * rx,
            y: plot_top + plot_h * (1.0 - ry),
        });
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(ip: &str, province: &str, operator: &str) -> SpeedTestNode {
        SpeedTestNode {
            ip: ip.into(),
            port: "65499".into(),
            name: String::new(),
            province: province.into(),
            city: String::new(),
            operator: operator.into(),
        }
    }

    #[test]
    fn node_label_and_region_fallbacks() {
        let mut n = SpeedTestNode::default();
        assert_eq!(n.label(), "测速节点");
        assert_eq!(n.region_label(), "");
        n.operator = "电信".into();
        assert_eq!(n.region_label(), "电信");
        n.province = "浙江".into();
        n.city = "杭州".into();
        assert_eq!(n.region_label(), "电信 · 浙江杭州");
        assert_eq!(n.label(), "电信 · 浙江杭州");
        n.name = "杭州电信 01".into();
        assert_eq!(n.label(), "杭州电信 01");
        assert_eq!(n.endpoint(), ":65499");
    }

    #[test]
    fn node_from_config_requires_ip_and_defaults_port() {
        assert!(SpeedTestNode::from_config("  ", "", "", "", "", "").is_none());
        let n = SpeedTestNode::from_config("1.2.3.4", "", "n", "p", "c", "o").unwrap();
        assert_eq!(n.port, "65499");
        assert_eq!(n.endpoint(), "1.2.3.4:65499");
    }

    #[test]
    fn local_defaults_prefer_same_province_and_operator() {
        let mut st = SpeedTestState::default();
        st.nodes = vec![
            node("10.0.0.1", "广东", "电信"),
            node("10.0.0.2", "浙江", "联通"),
            node("10.0.0.3", "浙江", "电信"),
        ];
        st.apply_local_defaults("浙江", "电信");
        assert_eq!(st.selected.as_ref().unwrap().ip, "10.0.0.3");
        // 只匹配运营商
        st.defaults_applied = false;
        st.apply_local_defaults("上海", "联通");
        assert_eq!(st.selected.as_ref().unwrap().ip, "10.0.0.2");
        // 只匹配省份
        st.defaults_applied = false;
        st.apply_local_defaults("广东", "移动");
        assert_eq!(st.selected.as_ref().unwrap().ip, "10.0.0.1");
    }

    #[test]
    fn begin_test_resets_and_latest_of_reads_reverse() {
        let mut st = SpeedTestState::default();
        st.selected = Some(node("10.0.0.9", "", ""));
        st.begin_test();
        assert!(st.running);
        assert_eq!(st.phase, Some(SpeedTestPhase::Latency));
        st.push_sample(SpeedTestPhase::Download, Duration::from_secs(1), 10.0);
        st.push_sample(SpeedTestPhase::Download, Duration::from_secs(2), 25.0);
        st.push_sample(SpeedTestPhase::Upload, Duration::from_secs(3), 5.0);
        assert_eq!(st.latest_of(SpeedTestPhase::Download), Some(25.0));
        st.finish(SpeedTestResult::success(25.0, 5.0, Some(12.0), None, Some(0.0)));
        assert!(!st.running);
        assert_eq!(st.phase, None);
        assert!(st.result.as_ref().unwrap().ok);
    }

    #[test]
    fn axis_selection_matches_upstream_tables() {
        assert_eq!(pick_axis(30.0, &AXIS_MBPS_STEPS), 40.0);
        assert_eq!(pick_axis(5000.0, &AXIS_MBPS_STEPS), 5000.0);
        assert_eq!(axis_max_mbps(&[]), 100.0);
        let s = vec![
            SpeedTestSample { phase: SpeedTestPhase::Download, elapsed: Duration::from_millis(1500), mbps: 42.0 },
            SpeedTestSample { phase: SpeedTestPhase::Upload, elapsed: Duration::from_millis(9000), mbps: 7.0 },
        ];
        assert_eq!(axis_max_mbps(&s), 60.0);
        assert_eq!(axis_max_seconds(&s), 12.0);
        assert_eq!(format_tick(100.0), "100");
        assert_eq!(format_tick(12.5), "12.5");
        assert_eq!(format_tick(8.0), "8");
    }

    #[test]
    fn smooth_segments_use_midpoint_x_controls() {
        let pts = vec![
            ChartPoint { x: 0.0, y: 10.0 },
            ChartPoint { x: 10.0, y: 20.0 },
            ChartPoint { x: 20.0, y: 0.0 },
        ];
        let segs = smooth_segments(&pts);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].c1, ChartPoint { x: 5.0, y: 10.0 });
        assert_eq!(segs[0].c2, ChartPoint { x: 5.0, y: 20.0 });
        assert_eq!(segs[1].p1, ChartPoint { x: 20.0, y: 0.0 });
        assert!(smooth_segments(&pts[..1]).is_empty());
    }

    #[test]
    fn series_points_map_into_plot() {
        let s = vec![SpeedTestSample {
            phase: SpeedTestPhase::Download,
            elapsed: Duration::from_secs(5),
            mbps: 50.0,
        }];
        let pts = series_points(&s, SpeedTestPhase::Download, 40.0, 10.0, 200.0, 100.0, 100.0, 10.0);
        assert_eq!(pts.len(), 1);
        assert!((pts[0].x - 140.0).abs() < 1e-3);
        assert!((pts[0].y - 60.0).abs() < 1e-3);
    }
}
