//! Thiết lập giao diện (lưu trong bảng settings, khóa `ui_prefs`):
//! - zoom: mức phóng giao diện (0.5 – 2.0)
//! - dashboard: bố cục trang Tổng quan { order, hidden, sizes, titles }

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value as J};

const KEY: &str = "ui_prefs";
pub const ZOOM_MIN: f64 = 0.5;
pub const ZOOM_MAX: f64 = 2.0;
/// Độ rộng ô trên lưới 12 cột: 1/4, 1/3, 1/2, 2/3, cả hàng
const WIDGET_SIZES: [i64; 5] = [3, 4, 6, 8, 12];
const MAX_WIDGETS: usize = 50;
const MAX_TITLE_CHARS: usize = 80;

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn id_list(v: Option<&J>) -> J {
    let mut out: Vec<String> = Vec::new();
    if let Some(J::Array(items)) = v {
        for item in items {
            if let Some(s) = item.as_str() {
                if valid_id(s) && !out.iter().any(|x| x == s) && out.len() < MAX_WIDGETS {
                    out.push(s.to_string());
                }
            }
        }
    }
    json!(out)
}

fn sanitize_dashboard(v: Option<&J>) -> J {
    let empty = Map::new();
    let obj = v.and_then(J::as_object).unwrap_or(&empty);

    let mut sizes = Map::new();
    if let Some(J::Object(m)) = obj.get("sizes") {
        for (k, v) in m.iter().take(MAX_WIDGETS) {
            if let Some(n) = v.as_i64() {
                if valid_id(k) && WIDGET_SIZES.contains(&n) {
                    sizes.insert(k.clone(), json!(n));
                }
            }
        }
    }
    let mut titles = Map::new();
    if let Some(J::Object(m)) = obj.get("titles") {
        for (k, v) in m.iter().take(MAX_WIDGETS) {
            if let Some(t) = v.as_str() {
                let t: String = t.trim().chars().filter(|c| !c.is_control()).take(MAX_TITLE_CHARS).collect();
                if valid_id(k) && !t.is_empty() {
                    titles.insert(k.clone(), json!(t));
                }
            }
        }
    }
    json!({
        "order": id_list(obj.get("order")),
        "hidden": id_list(obj.get("hidden")),
        "sizes": sizes,
        "titles": titles,
    })
}

pub fn clamp_zoom(z: f64) -> f64 {
    if !z.is_finite() {
        return 1.0;
    }
    (z.clamp(ZOOM_MIN, ZOOM_MAX) * 100.0).round() / 100.0
}

/// Chuẩn hóa toàn bộ thiết lập (bỏ giá trị lạ / ngoài giới hạn).
pub fn sanitize(v: &J) -> J {
    let zoom = v.get("zoom").and_then(J::as_f64).map(clamp_zoom).unwrap_or(1.0);
    json!({ "zoom": zoom, "dashboard": sanitize_dashboard(v.get("dashboard")) })
}

pub fn read(conn: &Connection) -> J {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key=?", [KEY], |r| r.get(0))
        .optional()
        .ok()
        .flatten();
    let parsed = raw.and_then(|s| serde_json::from_str::<J>(&s).ok()).unwrap_or(J::Null);
    sanitize(&parsed)
}

/// Gộp phần thay đổi (`zoom` và/hoặc `dashboard`) vào thiết lập hiện tại rồi lưu.
pub fn merge_and_save(conn: &Connection, current: &J, patch: &J) -> rusqlite::Result<J> {
    let mut next = current.clone();
    if let Some(z) = patch.get("zoom") {
        next["zoom"] = z.clone();
    }
    if let Some(d) = patch.get("dashboard") {
        next["dashboard"] = d.clone();
    }
    let clean = sanitize(&next);
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        rusqlite::params![KEY, clean.to_string()],
    )?;
    Ok(clean)
}

pub fn zoom_of(prefs: &J) -> f64 {
    prefs.get("zoom").and_then(J::as_f64).unwrap_or(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_values() {
        let v = sanitize(&json!({
            "zoom": 9.0,
            "dashboard": {
                "order": ["a", "a", "b c", "<x>", "ok-1"],
                "hidden": "nope",
                "sizes": { "a": 4, "b": 5, "c": "6" },
                "titles": { "a": "  Doanh thu  ", "b": "", "bad id": "x" }
            }
        }));
        assert_eq!(v["zoom"], 2.0);
        assert_eq!(v["dashboard"]["order"], json!(["a", "ok-1"]));
        assert_eq!(v["dashboard"]["hidden"], json!([]));
        assert_eq!(v["dashboard"]["sizes"], json!({ "a": 4 }));
        assert_eq!(v["dashboard"]["titles"], json!({ "a": "Doanh thu" }));
        assert_eq!(sanitize(&J::Null)["zoom"], 1.0);
        assert_eq!(clamp_zoom(1.234), 1.23);
    }
}
