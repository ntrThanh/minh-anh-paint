//! Chạy server không cần cửa sổ Tauri (để phát triển / kiểm thử trên trình duyệt).
//!   cargo run -p sma-core --bin sma-server -- [thư_mục_dữ_liệu] [cổng]

use std::path::PathBuf;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let data_dir = PathBuf::from(args.next().unwrap_or_else(|| "data".into()));
    let port: u16 = args.next().and_then(|p| p.parse().ok()).unwrap_or(sma_core::DEFAULT_PORT);

    let state = sma_core::init(sma_core::Config {
        data_dir: data_dir.clone(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        updater: None,
        window: None,
    })?;
    sma_core::start_backup_scheduler(state.clone());
    let addr = sma_core::serve(state, port).await?;
    println!("Sơn Minh Anh đang chạy: http://{addr}  (dữ liệu: {})", data_dir.display());
    tokio::signal::ctrl_c().await?;
    Ok(())
}
