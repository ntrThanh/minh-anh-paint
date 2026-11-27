use std::collections::HashMap;

use axum::extract::{Form, Multipart, Path, State};
use axum::Extension;
use minijinja::context;
use serde_json::json;

use crate::db::{query, query_one, RowExt};
use crate::error::HResult;
use crate::render::{attachment, redirect, url, Page, XLSX_MIME};
use crate::services::backup;
use crate::session::Session;
use crate::state::AppState;

type FormData = Form<HashMap<String, String>>;

fn back() -> axum::response::Response {
    redirect(&url("backup.index", &[]))
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

pub async fn index(State(st): State<AppState>, Extension(sess): Extension<Session>) -> HResult {
    let files = query(&st.db(), "SELECT * FROM backup_log ORDER BY id DESC", [])?;
    let db_files: Vec<_> = backup::list_db_backups(&st)
        .into_iter()
        .map(|(name, size, modified)| json!({ "filename": name, "file_size": size, "modified": modified }))
        .collect();
    let args = HashMap::new();
    Page { state: &st, session: &sess, endpoint: "backup.index", args: &args }.render(
        "backup.html",
        context! { files, db_files, data_dir => st.paths.data_dir.display().to_string() },
    )
}

pub async fn run(State(st): State<AppState>, Extension(sess): Extension<Session>, Form(form): FormData) -> HResult {
    if let Err(r) = sess.check_csrf_form(&form) {
        return Ok(r);
    }
    let result = backup::backup_all(&st, "thu_cong", true);
    match result {
        Ok(name) => sess.flash("success", format!("Sao lưu thành công: {name}")),
        Err(e) => sess.flash("error", format!("Lỗi sao lưu: {e:#}")),
    }
    Ok(back())
}

pub async fn download(State(st): State<AppState>, Extension(sess): Extension<Session>, Path(filename): Path<String>) -> HResult {
    if !safe_name(&filename) {
        sess.flash("error", "Tên file không hợp lệ.");
        return Ok(back());
    }
    let path = st.paths.backup_dir.join(&filename);
    match std::fs::read(&path) {
        Ok(bytes) => {
            let mime = if filename.ends_with(".xlsx") { XLSX_MIME } else { "application/octet-stream" };
            Ok(attachment(bytes, &filename, mime))
        }
        Err(_) => {
            sess.flash("error", "Tệp sao lưu không tồn tại.");
            Ok(back())
        }
    }
}

pub async fn delete(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    Path(id): Path<i64>,
    Form(form): FormData,
) -> HResult {
    if let Err(r) = sess.check_csrf_form(&form) {
        return Ok(r);
    }
    let conn = st.db();
    match query_one(&conn, "SELECT filename FROM backup_log WHERE id=?", [id])? {
        Some(row) => {
            let name = row.str("filename").to_string();
            if safe_name(&name) {
                let _ = std::fs::remove_file(st.paths.backup_dir.join(&name));
                // Xóa luôn bản .db đi kèm (cùng tên) của lần sao lưu này
                if let Some(base) = name.strip_suffix(".xlsx") {
                    let _ = std::fs::remove_file(st.paths.backup_dir.join(format!("{base}.db")));
                }
            }
            conn.execute("DELETE FROM backup_log WHERE id=?", [id])?;
            sess.flash("success", "Đã xóa bản sao lưu (cả file .xlsx và .db đi kèm).");
        }
        None => sess.flash("error", "Bản sao lưu không tồn tại."),
    }
    Ok(back())
}

/// Nhập file minhanh.db (vd: từ bản Python cũ). Sao lưu dữ liệu hiện tại trước.
pub async fn import_db(State(st): State<AppState>, Extension(sess): Extension<Session>, mut multipart: Multipart) -> HResult {
    let mut token = None;
    let mut file: Option<Vec<u8>> = None;
    let mut upload_error: Option<axum::extract::multipart::MultipartError> = None;
    loop {
        match multipart.next_field().await {
            Ok(Some(field)) => match field.name() {
                Some("csrf_token") => match field.text().await {
                    Ok(t) => token = Some(t),
                    Err(e) => { upload_error = Some(e); break; }
                },
                Some("db_file") => match field.bytes().await {
                    Ok(b) => file = Some(b.to_vec()),
                    Err(e) => { upload_error = Some(e); break; }
                },
                _ => {}
            },
            Ok(None) => break,
            Err(e) => { upload_error = Some(e); break; }
        }
    }
    // Lỗi tải lên (file quá lớn, bị ngắt giữa chừng...) -> báo đúng nguyên nhân, không đổi dữ liệu
    if let Some(e) = upload_error {
        let msg = if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
            "File quá lớn, không tải lên được.".to_string()
        } else {
            format!("Tải file lên thất bại (bị gián đoạn hoặc file lỗi): {}", e.body_text())
        };
        sess.flash("error", msg);
        return Ok(back());
    }
    if let Err(r) = sess.check_csrf(token.as_deref()) {
        return Ok(r);
    }
    let Some(bytes) = file.filter(|b| !b.is_empty()) else {
        sess.flash("error", "Vui lòng chọn file dữ liệu (.db).");
        return Ok(back());
    };
    let tmp = st.paths.data_dir.join("import_tmp.db");
    std::fs::write(&tmp, &bytes)?;
    let result = backup::restore_from_file(&st, &tmp, "truoc_nhap");
    let _ = std::fs::remove_file(&tmp);
    match result {
        Ok(saved) => sess.flash("success", format!("Đã nhập dữ liệu. Dữ liệu cũ được lưu tại {saved}.")),
        Err(e) => sess.flash("error", format!("Không nhập được dữ liệu: {e:#}")),
    }
    Ok(back())
}

/// Khôi phục từ một bản sao lưu .db trong thư mục backup.
pub async fn restore(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    Path(filename): Path<String>,
    Form(form): FormData,
) -> HResult {
    if let Err(r) = sess.check_csrf_form(&form) {
        return Ok(r);
    }
    if !safe_name(&filename) || !filename.ends_with(".db") {
        sess.flash("error", "Tên file không hợp lệ.");
        return Ok(back());
    }
    let src = st.paths.backup_dir.join(&filename);
    if !src.exists() {
        sess.flash("error", "Tệp sao lưu không tồn tại.");
        return Ok(back());
    }
    match backup::restore_from_file(&st, &src, "truoc_khoi_phuc") {
        Ok(saved) => sess.flash("success", format!("Đã khôi phục từ {filename}. Dữ liệu trước đó lưu tại {saved}.")),
        Err(e) => sess.flash("error", format!("Khôi phục thất bại: {e:#}")),
    }
    Ok(back())
}
