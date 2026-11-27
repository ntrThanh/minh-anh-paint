//! Sơn Minh Anh — lõi ứng dụng: server HTTP nội bộ (axum), SQLite, template minijinja.
//! Vỏ Tauri (`src-tauri`) chỉ việc gọi [`init`] + [`serve`] rồi mở cửa sổ tới địa chỉ server.

pub mod db;
pub mod error;
pub mod render;
pub mod routes;
pub mod services;
pub mod session;
pub mod state;
pub mod util;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use axum::extract::Request;
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::Router;

pub use state::{AppState, BoxFut, UpdateBackend, UpdateInfo, WindowControl};

/// Cổng cố định để localStorage (hóa đơn nháp, tùy chọn in) không bị mất giữa các lần mở app.
pub const DEFAULT_PORT: u16 = 47391;

pub struct Config {
    /// Thư mục chứa minhanh.db, backup/ ...
    pub data_dir: PathBuf,
    pub version: String,
    pub updater: Option<Arc<dyn UpdateBackend>>,
    /// Điều khiển cửa sổ (zoom). `None` khi chạy dạng server trên trình duyệt.
    pub window: Option<Arc<dyn WindowControl>>,
}

/// Mở/khởi tạo dữ liệu. Lỗi ở đây (vd: DB hỏng, DB của bản mới hơn) cần báo cho người dùng.
pub fn init(cfg: Config) -> anyhow::Result<AppState> {
    let backup_dir = cfg.data_dir.join("backup");
    std::fs::create_dir_all(&backup_dir)
        .with_context(|| format!("Không tạo được thư mục dữ liệu {}", backup_dir.display()))?;
    let db_path = cfg.data_dir.join("minhanh.db");
    let conn = db::open(&db_path)?;
    let ui_prefs = services::prefs::read(&conn);

    Ok(Arc::new(state::Inner {
        db: Mutex::new(conn),
        paths: state::Paths {
            data_dir: cfg.data_dir,
            db: db_path,
            backup_dir,
        },
        env: render::build_env(),
        updater: cfg.updater,
        version: cfg.version,
        update_error: Mutex::new(None),
        window: cfg.window,
        ui_prefs: Mutex::new(ui_prefs),
    }))
}

pub fn router(state: AppState) -> Router {
    routes::router()
        .layer(middleware::from_fn(session::layer))
        .layer(middleware::from_fn(host_guard))
        .with_state(state)
}

/// Chỉ nhận request gửi tới 127.0.0.1/localhost (chặn tấn công DNS rebinding từ trang web lạ).
async fn host_guard(req: Request, next: Next) -> Response {
    let ok = match req.headers().get(header::HOST).and_then(|h| h.to_str().ok()) {
        Some(host) => {
            let name = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host);
            matches!(name, "127.0.0.1" | "localhost")
        }
        None => false,
    };
    if !ok {
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }
    next.run(req).await
}

/// Chạy server ở nền. Ưu tiên cổng cố định (để localStorage giữ nguyên giữa các lần mở);
/// thử lại tới ~5 giây (vd: app cũ vừa cập nhật chưa thoát hẳn) rồi mới dùng cổng ngẫu nhiên.
pub async fn serve(state: AppState, preferred_port: u16) -> anyhow::Result<SocketAddr> {
    let mut listener = None;
    for _ in 0..25 {
        match tokio::net::TcpListener::bind(("127.0.0.1", preferred_port)).await {
            Ok(l) => {
                listener = Some(l);
                break;
            }
            Err(_) => tokio::time::sleep(std::time::Duration::from_millis(200)).await,
        }
    }
    let listener = match listener {
        Some(l) => l,
        None => {
            eprintln!("Cổng {preferred_port} đang bận, dùng cổng ngẫu nhiên (bản nháp lưu trong trình duyệt sẽ không thấy ở lần này)");
            tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?
        }
    };
    let addr = listener.local_addr()?;
    let app = router(state);
    tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            eprintln!("Server dừng: {err}");
        }
    });
    Ok(addr)
}

/// Mức zoom đã lưu (vỏ Tauri áp dụng khi mở cửa sổ).
pub fn saved_zoom(state: &AppState) -> f64 {
    services::prefs::zoom_of(&state.ui_prefs())
}

/// Sao lưu tự động mỗi 3 ngày (kiểm tra lúc khởi động và mỗi giờ).
pub fn start_backup_scheduler(state: AppState) {
    services::backup::start_scheduler(state);
}
