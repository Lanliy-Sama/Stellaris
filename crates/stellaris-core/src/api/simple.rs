/// 初始化日志器与共享 Tokio 运行时。
///
/// 必须在任何 EasyTier 实例创建之前调用，否则启动阶段的日志会丢失。
pub fn init_app() {
    crate::et_log::init();
    crate::api::p2p::ensure_runtime();
}
