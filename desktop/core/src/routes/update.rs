use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::Extension;
use serde_json::json;

use crate::error::HResult;
use crate::services::backup;
use crate::session::Session;
use crate::state::AppState;

/// JSON giống bản Python để giao diện (app.js) không phải sửa.
pub async fn check(State(st): State<AppState>) -> HResult {
    let mut body = json!({
        "current": st.version,
        "supported": st.updater.is_some(),
        "has_update": false,
        "latest": null,
        "notes": "",
        "error": null,
    });
    // Giữ lỗi cài đặt (không xóa khi đọc) để giao diện chắc chắn hiển thị được;
    // lỗi chỉ được xóa khi người dùng bấm cập nhật lần nữa.
    if let Some(err) = st.update_error.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        body["error"] = json!(err);
        return Ok(Json(body).into_response());
    }
    let Some(updater) = st.updater.clone() else {
        body["error"] = json!(
            "Bản này không tự cập nhật được (bản chạy thử hoặc bản cài .deb). \
             Hãy tải bản mới ở trang Releases trên GitHub: Windows dùng file *-setup.exe, Linux dùng file *.AppImage."
        );
        return Ok(Json(body).into_response());
    };
    match updater.check().await {
        Ok(Some(info)) => {
            body["has_update"] = json!(true);
            body["latest"] = json!(info.version);
            body["notes"] = json!(info.notes);
        }
        Ok(None) => body["latest"] = json!(st.version),
        Err(e) => body["error"] = json!(format!("Không kiểm tra được bản cập nhật: {e}")),
    }
    Ok(Json(body).into_response())
}

pub async fn apply(State(st): State<AppState>, Extension(sess): Extension<Session>, headers: HeaderMap) -> HResult {
    if let Err(r) = sess.check_csrf_header(&headers) {
        return Ok(r);
    }
    let fail = |msg: String| (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": msg }))).into_response();
    let Some(updater) = st.updater.clone() else {
        return Ok(fail("Chỉ cập nhật tự động được trên bản cài đặt.".into()));
    };
    *st.update_error.lock().unwrap_or_else(|e| e.into_inner()) = None;

    // 1. Kiểm tra + sao lưu dữ liệu trước khi đụng vào bất cứ thứ gì
    if let Err(e) = backup::backup_before_update(&st) {
        return Ok(fail(format!("{e:#}")));
    }
    // 2. Tải bản mới + kiểm tra chữ ký số
    let version = match updater.download().await {
        Ok(v) => v,
        Err(e) => return Ok(fail(format!("Tải bản cập nhật thất bại: {e}"))),
    };
    // 3. Trả lời trình duyệt trước, rồi mới cài (cài xong app tự khởi động lại)
    let st2 = st.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(800)).await;
        if let Err(e) = updater.install().await {
            *st2.update_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("Cài bản cập nhật thất bại: {e}"));
        }
    });
    Ok(Json(json!({ "ok": true, "version": version })).into_response())
}
