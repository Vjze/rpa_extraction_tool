pub use makepad_widgets;
pub mod app;
pub mod dialog;
pub mod enums;
pub mod unrpa_rayon_tokio;

use tokio::fs::File;
use tokio::io::{self, AsyncRead, AsyncSeek, BufReader, ReadBuf};
use std::io::SeekFrom;
use std::pin::Pin;
use std::task::{Context, Poll};

// 定义一个 trait 来抽象 RPA 文件的异步读取行为
// 它继承自 tokio 的 AsyncRead 和 AsyncSeek trait
pub trait RpaReader: AsyncRead + AsyncSeek + Send + Sync {
    // 此 trait 用于统一处理所有符合异步读取和查找能力的类型
}

// RpaTokioReader 封装了 tokio::io::BufReader<tokio::fs::File>
// 它代表一个支持异步操作的带缓冲 RPA 文件读取器。
pub struct RpaTokioReader {
    // 使用 tokio::io::BufReader 包装 tokio::fs::File，提供缓冲和异步支持
    buf_reader: BufReader<File>,
}

impl RpaTokioReader {
    /// 构造函数：接受一个已打开的 tokio::fs::File
    pub fn new(file: File) -> RpaTokioReader {
        RpaTokioReader {
            buf_reader: BufReader::new(file),
        }
    }

    /// 异步打开文件并创建 RpaTokioReader 实例的便捷方法
    pub async fn open(path: &str) -> io::Result<Self> {
        let file = File::open(path).await?;
        Ok(RpaTokioReader::new(file))
    }
}

// --- 修复点 1：实现 AsyncRead，委托给内部的 buf_reader ---
impl AsyncRead for RpaTokioReader {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        // 将调用委托给内部的 buf_reader
        Pin::new(&mut self.buf_reader).poll_read(cx, buf)
    }
}

// --- 修复点 2：实现 AsyncSeek，移除 poll_seek，添加 start_seek 和 poll_complete ---
// 必须手动实现 AsyncSeek，并将操作委托给内部的 buf_reader。
impl AsyncSeek for RpaTokioReader {
    // 启动寻址操作
    fn start_seek(
        mut self: Pin<&mut Self>,
        pos: SeekFrom,
    ) -> io::Result<()> {
        Pin::new(&mut self.buf_reader).start_seek(pos)
    }

    // 完成寻址操作，返回新的位置
    fn poll_complete(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<io::Result<u64>> {
        Pin::new(&mut self.buf_reader).poll_complete(cx)
    }

    // 注意：poll_seek 方法在较新版本中已被弃用，并由 start_seek/poll_complete 代替。
    // 如果您使用的是旧版本的 tokio，可能需要保留 poll_seek。
}

// 为 RpaTokioReader 实现 RpaReader trait
impl RpaReader for RpaTokioReader {}
