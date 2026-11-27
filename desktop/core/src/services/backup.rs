//! Sao lưu & khôi phục.
//! - Mỗi lần sao lưu tạo 2 file: `.xlsx` (để xem) và `.db` (bản đầy đủ để khôi phục).
//! - Trước khi cập nhật / nhập / khôi phục luôn có một bản `.db` của dữ liệu hiện tại.
//! - Chỉ giữ MAX_DB_BACKUPS bản `.db` mới nhất để không đầy ổ.

use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context};
use rusqlite::{params, Connection, OptionalExtension};

use crate::db;
use crate::services::export::backup_workbook;
use crate::state::AppState;
use crate::util::now_local;

const MAX_DB_BACKUPS: usize = 30;
const BACKUP_INTERVAL_DAYS: i64 = 3;

fn stamp() -> String {
    now_local().format("%Y_%m_%d_%H_%M_%S").to_string()
}

/// Sao lưu file .db (giữ toàn vẹn) với tên `<label>_<thời gian>.db`. Trả về tên file.
pub fn backup_db(st: &AppState, conn: &Connection, label: &str) -> anyhow::Result<String> {
    let name = format!("{}.db", unique_base(st, label));
    db::backup_to(conn, &st.paths.backup_dir.join(&name))?;
    Ok(name)
}

/// Tên gốc chưa trùng file nào: sao_luu_2026_11_27_10_30_05 (thêm _2, _3... nếu cần).
fn unique_base(st: &AppState, prefix: &str) -> String {
    let base = format!("{prefix}_{}", stamp());
    let taken = |b: &str| {
        st.paths.backup_dir.join(format!("{b}.xlsx")).exists() || st.paths.backup_dir.join(format!("{b}.db")).exists()
    };
    if !taken(&base) {
        return base;
    }
    (2..).map(|i| format!("{base}_{i}")).find(|b| !taken(b)).unwrap_or(base)
}

/// Sao lưu đầy đủ: .xlsx (ghi log, để xem) + .db cùng tên (để khôi phục). Trả về tên file .xlsx.
pub fn backup_all(st: &AppState, _label: &str, is_manual: bool) -> anyhow::Result<String> {
    let conn = st.db();
    let base = unique_base(st, "sao_luu");
    let xlsx_name = format!("{base}.xlsx");
    let bytes = backup_workbook(&conn)?;
    let xlsx_path = st.paths.backup_dir.join(&xlsx_name);
    std::fs::write(&xlsx_path, &bytes).with_context(|| format!("Không ghi được {}", xlsx_path.display()))?;
    db::backup_to(&conn, &st.paths.backup_dir.join(format!("{base}.db")))?;
    prune_db_backups(st);

    conn.execute(
        "INSERT INTO backup_log (filename, file_size, is_manual) VALUES (?, ?, ?)",
        params![xlsx_name, bytes.len() as i64, is_manual as i64],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO settings (key, value) VALUES ('last_backup', ?)",
        [now_local().format("%Y-%m-%dT%H:%M:%S").to_string()],
    )?;
    Ok(xlsx_name)
}

/// Gọi trước khi cài bản cập nhật.
pub fn backup_before_update(st: &AppState) -> anyhow::Result<String> {
    let conn = st.db();
    if !db::integrity_ok(&conn)? {
        bail!("Dữ liệu đang có lỗi (integrity_check thất bại). Hủy cập nhật, hãy liên hệ hỗ trợ.");
    }
    let name = backup_db(st, &conn, &format!("truoc_cap_nhat_{}", st.version))?;
    // Gộp WAL vào file chính để file DB tự đủ trước khi app tắt
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
    prune_db_backups(st);
    Ok(name)
}

/// Thay dữ liệu hiện tại bằng file `src` (đã kiểm tra), có sao lưu trước. Trả về tên bản sao lưu.
pub fn restore_from_file(st: &AppState, src: &Path, label: &str) -> anyhow::Result<String> {
    if src == st.paths.db.as_path() {
        bail!("Không thể khôi phục từ chính file dữ liệu đang dùng");
    }
    db::validate_external(src)?;
    let mut conn = st.db();
    let saved = backup_db(st, &conn, label)?;
    db::restore_from(&mut conn, src)?;
    if !db::integrity_ok(&conn)? {
        // Rất hiếm: quay lại bản vừa sao lưu
        db::restore_from(&mut conn, &st.paths.backup_dir.join(&saved))?;
        bail!("Dữ liệu sau khi khôi phục bị lỗi, đã quay lại dữ liệu cũ");
    }
    st.set_ui_prefs(crate::services::prefs::read(&conn));
    // Dọn bản cũ SAU khi khôi phục (tránh xóa mất chính file nguồn)
    prune_db_backups(st);
    Ok(saved)
}

/// Danh sách bản sao lưu .db (mới nhất trước): (tên, kích thước byte, thời gian).
pub fn list_db_backups(st: &AppState) -> Vec<(String, u64, String)> {
    let mut out: Vec<(String, u64, std::time::SystemTime)> = std::fs::read_dir(&st.paths.backup_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".db") {
                return None;
            }
            let meta = e.metadata().ok()?;
            Some((name, meta.len(), meta.modified().ok()?))
        })
        .collect();
    out.sort_by(|a, b| b.2.cmp(&a.2));
    out.into_iter()
        .map(|(n, size, t)| {
            let dt: chrono::DateTime<chrono::Local> = t.into();
            (n, size, dt.format("%Y-%m-%d %H:%M").to_string())
        })
        .collect()
}

fn prune_db_backups(st: &AppState) {
    for (name, _, _) in list_db_backups(st).into_iter().skip(MAX_DB_BACKUPS) {
        let _ = std::fs::remove_file(st.paths.backup_dir.join(name));
    }
}

fn due_for_backup(conn: &Connection) -> bool {
    let last: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key='last_backup'", [], |r| r.get(0))
        .optional()
        .ok()
        .flatten();
    let Some(last) = last.filter(|s| !s.is_empty()) else { return true };
    // Bản Python lưu dạng isoformat có thể kèm micro giây
    let parsed = chrono::NaiveDateTime::parse_from_str(&last, "%Y-%m-%dT%H:%M:%S%.f")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(&last, "%Y-%m-%dT%H:%M:%S"));
    match parsed {
        Ok(dt) => (now_local().naive_local() - dt).num_days() >= BACKUP_INTERVAL_DAYS,
        Err(_) => true,
    }
}

pub fn check_and_auto_backup(st: &AppState) {
    let due = due_for_backup(&st.db());
    if due {
        if let Err(e) = backup_all(st, "tu_dong", false) {
            eprintln!("Lỗi sao lưu tự động: {e:#}");
        }
    }
}

pub fn start_scheduler(st: AppState) {
    tokio::spawn(async move {
        loop {
            let s = st.clone();
            let _ = tokio::task::spawn_blocking(move || check_and_auto_backup(&s)).await;
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    });
}
