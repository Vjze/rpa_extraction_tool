use flate2::read::ZlibDecoder;
use makepad_widgets::Cx;
use memmap2::Mmap;
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Read, Write},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
    marker::Unpin, // 引入 Unpin trait
};
use crate::{ 
    enums::{UnrpaState, UnrparcError}, RpaReader, RpaTokioReader,
};
use anyhow::Result;
use rayon::prelude::*;
// 引入 tokio 异步 I/O 扩展
use tokio::io::{AsyncReadExt, AsyncSeekExt}; 

#[derive(Clone)]
pub struct RpaFile {
    pub name: String,
    pub offset: i64,
    pub size: i64, // 注意：这里通常指解压后的大小
    // 如果RPA索引提供，可以添加 compressed_size: i64
}

/// 表示一个已打开的 RPA 存档，并提供与其内容交互的方法。
// FIX: 添加 Unpin 约束，确保 R 类型可以安全地跨越 await 点。
pub struct RpaArchive<R: RpaReader + Unpin> {
    reader: R,
    pub total_decompressed_size: u64, // 所有解压后文件的总大小
    total_processing_start_time: Instant,
    files_cache: Option<Vec<RpaFile>>,
}

impl<R: RpaReader + Unpin> RpaArchive<R> {
    /// 从给定的 RpaReader 创建一个新的 `RpaArchive` 实例。
    pub fn new(reader: R) -> Self {
        RpaArchive {
            reader,
            total_decompressed_size: 0,
            total_processing_start_time: Instant::now(), // 在这里开始计时
            files_cache: None,
        }
    }

    /// 扫描 RPA 存档，返回 RpaFile 列表，并计算总的解压后大小。
    // 转换为异步函数
    pub async fn scan(&mut self) -> Result<&Vec<RpaFile>, UnrparcError> {
        // 使用 .await 进行异步寻址
        self.reader.seek(std::io::SeekFrom::Start(0)).await?; 
        let mut bytes = [0u8; 10];
        // 使用 .await 进行异步读取
        self.reader.read_exact(&mut bytes).await?; 
        // 使用 .await 进行异步寻址
        self.reader.seek(std::io::SeekFrom::Start(0)).await?; 

        let files = if bytes.starts_with(b"RPA-3.0 ") {
            self.scan_rpa().await? // 调用异步的 scan_rpa 方法
        } else {
            return Err(UnrparcError::InvalidRpaFormat); // 更具体的错误
        };

        // ****** 计算并存储总大小 ******
        let mut total_size = 0u64;
        for file in &files {
            total_size += file.size as u64; // 累加每个文件的未压缩大小
        }
        self.total_decompressed_size = total_size; // 存储到结构体字段中

        // 仅在 scan 阶段通知总大小，不在这里触发 "Extracting"
        Cx::post_action(UnrpaState::SetTotalSize(self.total_decompressed_size));

        self.files_cache = Some(files);
        Ok(self.files_cache.as_ref().unwrap())
    }

    /// 提取 RPA 存档中的所有文件。
    // 转换为异步函数
    pub async fn extract_all(&mut self) -> Result<Vec<(RpaFile, Vec<u8>)>, UnrparcError> {
        self.extract_predicate(|_| true).await
    }

    /// `predicate`: 一个闭包，用于判断是否应该提取某个文件。
    // 转换为异步函数
    pub async fn extract_predicate<F>(
        &mut self,
        predicate: F,
    ) -> Result<Vec<(RpaFile, Vec<u8>)>, UnrparcError>
    where
        F: Fn(&RpaFile) -> bool,
    {
        let files = self.scan().await?; // 每次调用extract_predicate都会重新scan，如果多次调用需优化
        if files.is_empty() {
            return Err(UnrparcError::CorruptedRpaIndex); // 更具体的错误
        }
        let files_to_extract = files.clone();
        let mut result_files: Vec<(RpaFile, Vec<u8>)> = Vec::new();
        for file in files_to_extract {
            if predicate(&file) {
                // 调用异步的 extract_file
                let res = self.extract_file(file).await?; 
                result_files.push(res);
            }
        }
        Ok(result_files)
    }

    /// (私有方法) 执行 RPA 文件的实际扫描逻辑。
    // 转换为异步函数
    async fn scan_rpa(&mut self) -> Result<Vec<RpaFile>, UnrparcError> {
        let mut header = [0u8; 40];
        // 异步读取头部
        self.reader.read_exact(&mut header).await?; 

        let offset_str = String::from_utf8_lossy(&header[8..24]);
        let offset = u64::from_str_radix(&offset_str, 16)?;

        let key_str = String::from_utf8_lossy(&header[25..33]);
        let key = u32::from_str_radix(&key_str, 16)?;

        // 异步寻址到索引位置
        self.reader.seek(std::io::SeekFrom::Start(offset)).await?; 

        // --- 异步读取压缩索引数据 ---
        let mut compressed_buf = Vec::new();
        // 使用 AsyncReadExt 的 read_to_end 异步读取剩余数据
        self.reader.read_to_end(&mut compressed_buf).await?;

        // --- 同步解压索引数据 (在 tokio 运行时上运行此同步操作是可接受的) ---
        let mut buf = Vec::new();
        // ZlibDecoder 作用于内存中的 slice(&[u8])，该 slice 实现了 std::io::Read
        let mut decoder = ZlibDecoder::new(compressed_buf.as_slice());
        decoder.read_to_end(&mut buf)?; // 同步调用

        // 后续的解析逻辑不变
        let index_raw: serde_pickle::Value = serde_pickle::from_slice(&buf, Default::default())?;

        let index = match index_raw {
            serde_pickle::Value::Dict(index) => index,
            _ => return Err(UnrparcError::CorruptedRpaIndex), // 更具体的错误
        };

        Self::fetch_files_from_index(index, key)
    }

    /// (私有方法) 从 Pickle 索引中解析文件信息。
    // 此方法不进行 I/O，保持同步
    fn fetch_files_from_index(
        index: BTreeMap<serde_pickle::HashableValue, serde_pickle::Value>,
        key: u32,
    ) -> Result<Vec<RpaFile>, UnrparcError> {
        let mut files = Vec::new();
        for (file_name_val, value) in index {
            let real_val = match value {
                serde_pickle::Value::List(ref v) => match &v[0] {
                    serde_pickle::Value::List(v) => v,
                    _ => return Err(UnrparcError::CorruptedRpaIndex), // 更具体的错误
                },
                _ => return Err(UnrparcError::CorruptedRpaIndex), // 更具体的错误
            };

            let offset = match real_val[0] {
                serde_pickle::Value::I64(offset) => offset,
                _ => return Err(UnrparcError::CorruptedRpaIndex),
            };

            let size = match real_val[1] {
                serde_pickle::Value::I64(size) => size,
                _ => return Err(UnrparcError::CorruptedRpaIndex),
            };

            let real_name = match file_name_val {
                serde_pickle::HashableValue::String(name) => name,
                _ => return Err(UnrparcError::CorruptedRpaIndex),
            };

            files.push(RpaFile {
                name: real_name.clone(),
                offset: offset ^ key as i64, // 解密偏移量
                size: size ^ key as i64,     // 解密大小 (通常是解压后大小)
            });
        }
        Ok(files)
    }

    /// (私有方法) 提取单个文件的数据。
    // 转换为异步函数
    async fn extract_file(&mut self, file: RpaFile) -> Result<(RpaFile, Vec<u8>), UnrparcError> {
        // 异步寻址
        self.reader
            .seek(std::io::SeekFrom::Start(file.offset as u64)).await?;

        let mut buf = vec![0u8; file.size as usize]; // 注意：这里仍是读取整个文件到内存
        // 异步读取
        self.reader.read_exact(&mut buf).await?; 

        Ok((file, buf))
    }

    // run_export_mmap 不使用 self.reader，保持同步，但可能会在 spawn_blocking 中被调用
    pub fn run_export_mmap(
        &mut self,
        source: PathBuf,
        files_info: Vec<RpaFile>,
    ) -> Result<(), UnrparcError> {
        let file = File::open(&source.display().to_string())?;
        let mmap = unsafe { Mmap::map(&file)? };
        let output_dir = source.with_extension("");

        // ... (Directory creation logic remains the same)
        let mut parent_dirs_to_create = HashSet::new();
        for file_meta in &files_info {
            if let Some(parent_dir) = output_dir.join(&file_meta.name).parent() {
                parent_dirs_to_create.insert(parent_dir.to_path_buf());
            }
        }
        for dir in parent_dirs_to_create {
            fs::create_dir_all(&dir).map_err(UnrparcError::IoError)?;
        }

        let total_writeten = Arc::new(AtomicU64::new(0));
        let total_decompressed_size = self.get_total_decompressed_size();
        let start_time = self.total_processing_start_time;

        files_info
            .into_par_iter()
            .try_for_each(move |file_meta| -> Result<(), UnrparcError> {
                let start = file_meta.offset as usize;
                let end = start + file_meta.size as usize;
                let slice_to_write = &mmap[start..end];

                let full_output_path = output_dir.join(&file_meta.name);

                let output_file = File::create(&full_output_path).map_err(UnrparcError::IoError)?;

                let mut writer = BufWriter::new(output_file);

                writer
                    .write_all(slice_to_write)
                    .map_err(UnrparcError::IoError)?;

                writer.flush().map_err(UnrparcError::IoError)?;

                let bytes_written_for_this_file = slice_to_write.len() as u64;
                let current_total_written = total_writeten
                    .fetch_add(bytes_written_for_this_file, Ordering::Relaxed)
                    + bytes_written_for_this_file;

                let progress_percentage = if total_decompressed_size > 0 {
                    current_total_written as f64 / total_decompressed_size as f64
                } else {
                    0.0
                };
                let elapsed = start_time.elapsed();
                let speed =
                    current_total_written as f32 / (1024.0 * 1024.0) / elapsed.as_secs_f32();

                Cx::post_action(UnrpaState::SetProgress((progress_percentage, speed)));

                Ok(())
            })?;

        Ok(())
    }
    // 公共方法来获取总大小，方便外部访问
    pub fn get_total_decompressed_size(&self) -> u64 {
        self.total_decompressed_size
    }
}

// 导出任务的主入口函数
// 转换为异步函数，并使用 RpaTokioReader
pub async fn run_export(source: PathBuf) -> Result<UnrpaState, UnrparcError> {
    let archive_path = source.display().to_string();
    // 使用 RpaTokioReader::open 异步打开文件
    let reader = RpaTokioReader::open(&archive_path).await?; 
    let mut archive = RpaArchive::new(reader);

    // 先扫描文件，计算总大小并通知UI
    // 调用异步的 scan 方法
    let files_info_ref = archive.scan().await?; 
    let files_info = files_info_ref.clone();

    // run_export_mmap 是同步的，如果此函数在 Tokio 运行时的主循环中被调用，
    // 应该考虑将其放入 tokio::task::spawn_blocking 中以避免阻塞。
    // 但鉴于 rayong::prelude::* 已经在内部用于并行处理，这里暂时保持同步调用。
    let _ = archive.run_export_mmap(source, files_info)?;
    let final_elapsed = archive.total_processing_start_time.elapsed().as_secs_f32();

    // 发送导出完成信号
    Ok(UnrpaState::ExportFinished(final_elapsed))
}
