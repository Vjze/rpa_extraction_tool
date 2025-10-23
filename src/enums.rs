use std::io;
use std::num::ParseIntError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum UnrparcError {
    #[error("I/O 错误: {0}")]
    IoError(#[from] io::Error), // 使用 IoError 更通用
    #[error("整数解析错误: {0}")]
    ParseIntError(#[from] ParseIntError),
    #[error("数据解析错误: {0}")]
    SerdePickleError(#[from] serde_pickle::Error),
    #[error("文件选择已取消。")] // 简化措辞
    FileDialogClosed,
    #[error("文件格式无效，这不是一个支持的RPA文件。")]
    InvalidRpaFormat,
    #[error("RPA索引损坏或无法解析。")]
    CorruptedRpaIndex,
    #[error("文件或目录未找到: {0}")] // 措辞更准确
    FileNotFound(String),
    #[error("发生未知错误。")]
    UnknownError,
}
#[derive(Debug)]
pub enum UnrpaState {
    Starting,
    SetTotalSize(u64),
    SetProgress((f64, f32)),
    ExportFinished(f32),
}
