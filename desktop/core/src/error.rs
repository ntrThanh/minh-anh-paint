use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};

/// Lỗi chung của handler -> trang lỗi 500 dễ đọc.
pub struct AppError(pub anyhow::Error);

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(err: E) -> Self {
        AppError(err.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        eprintln!("Lỗi xử lý request: {:#}", self.0);
        let msg = crate::util::html_escape(&format!("{:#}", self.0));
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(format!(
                "<!doctype html><meta charset=utf-8><title>Lỗi</title>\
                 <div style=\"font-family:sans-serif;max-width:640px;margin:60px auto\">\
                 <h2>Đã xảy ra lỗi</h2><p>{msg}</p><p><a href=\"/dashboard\">Về trang chủ</a></p></div>"
            )),
        )
            .into_response()
    }
}

pub type HResult = Result<Response, AppError>;
