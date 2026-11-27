use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
}

/// Do vỏ Tauri cung cấp (tauri-plugin-updater). Chạy dạng server độc lập thì không có.
pub trait UpdateBackend: Send + Sync {
    /// Kiểm tra bản mới. `None` = đang dùng bản mới nhất.
    fn check(&self) -> BoxFut<'_, Result<Option<UpdateInfo>, String>>;
    /// Tải + kiểm tra chữ ký bản mới, giữ lại để cài. Trả về version.
    fn download(&self) -> BoxFut<'_, Result<String, String>>;
    /// Cài bản đã tải và khởi động lại app (thường không trả về).
    fn install(&self) -> BoxFut<'_, Result<(), String>>;
}

pub struct Paths {
    pub data_dir: PathBuf,
    pub db: PathBuf,
    pub backup_dir: PathBuf,
}

pub struct Inner {
    pub db: Mutex<Connection>,
    pub paths: Paths,
    pub env: minijinja::Environment<'static>,
    pub updater: Option<Arc<dyn UpdateBackend>>,
    pub version: String,
    pub update_error: Mutex<Option<String>>,
}

impl Inner {
    /// Khóa kết nối DB (app một người dùng nên 1 kết nối là đủ).
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub type AppState = Arc<Inner>;
