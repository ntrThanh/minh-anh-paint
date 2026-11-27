pub mod analytics;
pub mod backup;
pub mod bills;
pub mod dashboard;
pub mod products;
pub mod settings;
pub mod update;

use axum::extract::{DefaultBodyLimit, Path};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;

use crate::render::{redirect, static_file};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(|| async { redirect("/dashboard") }))
        .route("/static/{*path}", get(|Path(path): Path<String>| async move { static_file(&path) }))
        .route("/dashboard", get(dashboard::index))
        // Sản phẩm
        .route("/products", get(products::index))
        .route("/products/add", get(products::add_form).post(products::add))
        .route("/products/edit/{id}", get(products::edit_form).post(products::edit))
        .route("/products/delete/{id}", post(products::delete))
        .route("/products/api/search", get(products::search_api))
        .route("/products/export", get(products::export_excel))
        // Hóa đơn
        .route("/bills", get(bills::index))
        .route("/bills/create", get(bills::create_form).post(bills::create))
        .route("/bills/print-options", get(bills::get_print_options).post(bills::save_print_options))
        .route("/bills/customer-summary", get(bills::customer_summary))
        .route("/bills/customer-invoices/print", get(bills::print_customer_invoices))
        .route("/bills/export", get(bills::export_excel))
        .route("/bills/delete/{id}", post(bills::delete))
        .route("/bills/{id}", get(bills::detail))
        .route("/bills/{id}/print", get(bills::print_bill))
        .route("/bills/{id}/discount", post(bills::update_discount))
        .route("/bills/{id}/excel", get(bills::export_detail_excel))
        // Thống kê, sao lưu, cập nhật
        .route("/analytics", get(analytics::index))
        .route("/backup", get(backup::index))
        .route("/backup/run", post(backup::run))
        .route("/backup/download/{filename}", get(backup::download))
        .route("/backup/delete/{id}", post(backup::delete))
        .route(
            "/backup/import",
            post(backup::import_db).layer(DefaultBodyLimit::max(1024 * 1024 * 1024)),
        )
        .route("/backup/restore/{filename}", post(backup::restore))
        .route("/settings/ui", get(settings::get_ui).post(settings::save_ui))
        .route("/update/check", get(update::check))
        .route("/update/apply", post(update::apply))
        .fallback(not_found)
        // JSON tùy chọn in có thể chứa ảnh QR ~2MB
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024))
}

async fn not_found() -> Response {
    use axum::response::IntoResponse;
    (axum::http::StatusCode::NOT_FOUND, "Không tìm thấy trang").into_response()
}
