//! 事件流：纯 Rust 的非阻塞订阅通道。
//!
//! 取代 flutter_rust_bridge 的 `StreamSink`：核心只负责 `add`，
//! 订阅端（GPUI 状态层）持有接收端并转发到 UI。

use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

/// 事件发送端；接收端被丢弃后 [`StreamSink::add`] 返回 `Err`。
pub struct StreamSink<T> {
    sender: Arc<Mutex<Option<UnboundedSender<T>>>>,
}

impl<T> Clone for StreamSink<T> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
        }
    }
}

impl<T> std::fmt::Debug for StreamSink<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StreamSink").finish()
    }
}

impl<T> StreamSink<T> {
    /// 新建一对通道：发送端交给核心，接收端交给订阅者。
    pub fn channel() -> (Self, UnboundedReceiver<T>) {
        let (sender, receiver) = unbounded_channel();
        (
            Self {
                sender: Arc::new(Mutex::new(Some(sender))),
            },
            receiver,
        )
    }

    /// 非阻塞推送；无人订阅时返回原值。
    pub fn add(&self, value: T) -> Result<(), T> {
        let mut guard = match self.sender.lock() {
            Ok(guard) => guard,
            Err(_) => return Err(value),
        };
        match guard.as_ref() {
            Some(sender) => sender.send(value).map_err(|error| error.0),
            None => Err(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivers_until_receiver_dropped() {
        let (sink, mut receiver) = StreamSink::channel();
        assert!(sink.add(1).is_ok());
        assert_eq!(receiver.try_recv(), Ok(1));
        drop(receiver);
        assert_eq!(sink.add(2), Err(2));
    }
}
