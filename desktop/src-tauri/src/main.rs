// Ẩn cửa sổ console đen trên Windows ở bản phát hành
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;

use sma_core::{BoxFut, UpdateBackend, UpdateInfo, WindowControl};
use tauri::webview::DownloadEvent;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tauri_plugin_updater::{Update, UpdaterExt};

const APP_TITLE: &str = "Sơn Minh Anh";

/// Bản chính. Bản phụ (build bằng tauri.second.conf.json) có identifier/productName khác
/// nên có thư mục dữ liệu, cổng, khóa chạy-một-cửa-sổ riêng và không tự cập nhật.
const MAIN_IDENTIFIER: &str = "vn.sonminhanh.quanlyban";
const MAIN_PRODUCT: &str = "SonMinhAnh";

/// Cập nhật qua tauri-plugin-updater: đọc latest.json trên GitHub Releases,
/// tải bộ cài, KIỂM TRA CHỮ KÝ SỐ, cài rồi khởi động lại.
struct TauriUpdater {
    app: AppHandle,
    pending: tokio::sync::Mutex<Option<(Update, Vec<u8>)>>,
}

impl TauriUpdater {
    async fn find(&self) -> Result<Option<Update>, String> {
        let updater = self.app.updater().map_err(|e| e.to_string())?;
        updater.check().await.map_err(|e| e.to_string())
    }
}

impl UpdateBackend for TauriUpdater {
    fn check(&self) -> BoxFut<'_, Result<Option<UpdateInfo>, String>> {
        Box::pin(async move {
            Ok(self.find().await?.map(|u| UpdateInfo {
                version: u.version.clone(),
                notes: u.body.clone().unwrap_or_default(),
            }))
        })
    }

    fn download(&self) -> BoxFut<'_, Result<String, String>> {
        Box::pin(async move {
            let update = self.find().await?.ok_or("Bạn đang dùng phiên bản mới nhất.")?;
            // download() xác minh chữ ký bằng khóa công khai trong tauri.conf.json
            let bytes = update.download(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
            let version = update.version.clone();
            *self.pending.lock().await = Some((update, bytes));
            Ok(version)
        })
    }

    fn install(&self) -> BoxFut<'_, Result<(), String>> {
        Box::pin(async move {
            let (update, bytes) = self.pending.lock().await.take().ok_or("Chưa tải bản cập nhật.")?;
            // Windows: bộ cài NSIS chạy ở chế độ passive, tự thoát app cũ rồi mở lại app mới
            // (hàm install không trả về).
            update.install(bytes).map_err(|e| e.to_string())?;
            relaunch_after_exit(&self.app);
            Ok(())
        })
    }
}

/// Phóng to/thu nhỏ cửa sổ app bằng zoom gốc của WebView.
struct TauriWindow {
    app: AppHandle,
}

impl WindowControl for TauriWindow {
    fn set_zoom(&self, zoom: f64) {
        if let Some(window) = self.app.get_webview_window("main") {
            let _ = window.set_zoom(zoom);
        }
    }
}

/// Mở lại app SAU KHI tiến trình hiện tại đã thoát hẳn, để bản mới lấy lại được
/// cổng 47391 (giữ localStorage) và không bị khóa chạy-một-cửa-sổ chặn.
fn relaunch_after_exit(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    {
        // Bản AppImage: biến APPIMAGE trỏ tới file AppImage vừa được thay
        let target = std::env::var_os("APPIMAGE")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok());
        if let Some(target) = target {
            let pid = std::process::id().to_string();
            // Chờ tiến trình cũ thoát (tối đa ~10s) rồi mới chạy bản mới
            let spawned = std::process::Command::new("sh")
                .arg("-c")
                .arg(r#"i=0; while kill -0 "$1" 2>/dev/null && [ $i -lt 50 ]; do sleep 0.2; i=$((i+1)); done; exec "$0""#)
                .arg(&target)
                .arg(&pid)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            if spawned.is_ok() {
                app.exit(0);
                return;
            }
        }
        app.restart();
    }
    #[cfg(not(target_os = "linux"))]
    app.restart();
}

/// Bộ cập nhật chỉ áp dụng được cho bộ cài Windows (NSIS) và Linux AppImage.
/// Bản .deb (cài qua apt) hay bản chạy thử thì không bật để tránh báo "có thể cập nhật" sai.
fn updater_supported() -> bool {
    if cfg!(debug_assertions) {
        return false;
    }
    if cfg!(target_os = "windows") {
        return true;
    }
    if cfg!(target_os = "linux") {
        return std::env::var_os("APPIMAGE").is_some();
    }
    false
}

fn show_fatal(app: &AppHandle, message: String) {
    let handle = app.clone();
    app.dialog()
        .message(message)
        .title(APP_TITLE)
        .kind(MessageDialogKind::Error)
        .show(move |_| handle.exit(1));
}

/// Không ghi đè file đã có: bao_cao.xlsx -> bao_cao (1).xlsx
fn unique_path(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let dir = path.parent().map(PathBuf::from).unwrap_or_default();
    (1..)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(path)
}

fn main() {
    // Linux: tắt compositing của WebKitGTK -> giảm ~80MB RAM (app chủ yếu là bảng biểu, không cần GPU)
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none() {
        std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
    }

    tauri::Builder::default()
        // Chỉ cho chạy 1 cửa sổ app (tránh 2 tiến trình cùng ghi một DB)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let handle = app.handle().clone();
            let is_main = app.config().identifier == MAIN_IDENTIFIER;
            let product = app.config().product_name.clone().unwrap_or_else(|| MAIN_PRODUCT.into());
            // Bản phụ "SonMinhAnh2" -> hậu tố "2": dùng cho tiêu đề cửa sổ và cổng riêng
            let suffix = product.strip_prefix(MAIN_PRODUCT).unwrap_or(&product).to_string();
            let title = if is_main { APP_TITLE.to_string() } else { format!("{APP_TITLE} {suffix}") };
            // Cổng cố định riêng cho mỗi bản để bản nháp lưu trong trình duyệt không bị mất
            let port = if is_main {
                sma_core::DEFAULT_PORT
            } else {
                sma_core::DEFAULT_PORT + suffix.parse::<u16>().unwrap_or(2).clamp(2, 100) - 1
            };
            // Windows: %APPDATA%\<productName>  |  Linux: ~/.local/share/<productName>
            let data_dir = app.path().data_dir()?.join(&product);
            let download_dir = app.path().download_dir().unwrap_or_else(|_| data_dir.clone());

            // Kênh cập nhật chỉ phát hành bản chính -> bản phụ không tự cập nhật (tránh bị cài đè)
            let updater: Option<Arc<dyn UpdateBackend>> = if is_main && updater_supported() {
                Some(Arc::new(TauriUpdater {
                    app: handle.clone(),
                    pending: tokio::sync::Mutex::new(None),
                }))
            } else {
                None
            };
            let config = sma_core::Config {
                data_dir: data_dir.clone(),
                version: app.package_info().version.to_string(),
                updater,
                window: Some(Arc::new(TauriWindow { app: handle.clone() })),
            };
            let state = match sma_core::init(config) {
                Ok(s) => s,
                Err(e) => {
                    show_fatal(&handle, format!("Không mở được dữ liệu ({}):\n\n{e:#}", data_dir.display()));
                    return Ok(());
                }
            };

            let initial_zoom = sma_core::saved_zoom(&state);
            let addr = tauri::async_runtime::block_on(async {
                sma_core::start_backup_scheduler(state.clone());
                sma_core::serve(state, port).await
            });
            let addr = match addr {
                Ok(a) => a,
                Err(e) => {
                    show_fatal(&handle, format!("Không khởi động được máy chủ nội bộ:\n\n{e:#}"));
                    return Ok(());
                }
            };

            let url = format!("http://127.0.0.1:{}/dashboard", addr.port()).parse()?;
            let dl_handle = handle.clone();
            let dl_title = title.clone();
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title(&title)
                .inner_size(1280.0, 820.0)
                .min_inner_size(960.0, 600.0)
                .maximized(true)
                // File Excel / sao lưu tải về: lưu vào thư mục Downloads và báo cho người dùng
                .on_download(move |_webview, event| {
                    match event {
                        DownloadEvent::Requested { destination, .. } => {
                            let name = destination
                                .file_name()
                                .map(|n| n.to_owned())
                                .unwrap_or_else(|| "tai_xuong".into());
                            *destination = unique_path(download_dir.join(name));
                        }
                        DownloadEvent::Finished { path, success, .. } => {
                            let msg = match (success, path) {
                                (true, Some(p)) => format!("Đã lưu file:\n{}", p.display()),
                                (true, None) => "Đã tải xong file vào thư mục Downloads.".to_string(),
                                _ => "Tải file thất bại.".to_string(),
                            };
                            dl_handle.dialog().message(msg).title(&dl_title).show(|_| {});
                        }
                        _ => {}
                    }
                    true
                })
                .build()?;
            if (initial_zoom - 1.0).abs() > f64::EPSILON {
                let _ = window.set_zoom(initial_zoom);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Lỗi khởi động ứng dụng");
}
