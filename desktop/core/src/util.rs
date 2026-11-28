use rusqlite::Connection;
use serde_json::Value as J;

/// Giống `sanitize()` bản Python: None -> "", bỏ khoảng trắng 2 đầu.
pub fn sanitize(v: Option<&str>) -> String {
    v.unwrap_or("").trim().to_string()
}

pub fn j_str(v: Option<&J>) -> String {
    match v {
        Some(J::String(s)) => s.trim().to_string(),
        Some(J::Number(n)) => n.to_string(),
        Some(J::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

/// Giống int() của Python cho dữ liệu JSON: 5, 5.0, "5" đều được.
pub fn j_int(v: Option<&J>) -> Option<i64> {
    match v? {
        J::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.is_finite()).map(|f| f.trunc() as i64)),
        J::String(s) => s.trim().parse().ok(),
        J::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

/// Giống float() của Python cho dữ liệu JSON.
pub fn j_float(v: Option<&J>) -> Option<f64> {
    match v? {
        J::Number(n) => n.as_f64(),
        J::String(s) => s.trim().parse().ok().filter(|f: &f64| f.is_finite()),
        J::Bool(b) => Some(*b as i64 as f64),
        _ => None,
    }
}

/// Đọc số từ form: chấp nhận "1,250,000" hoặc "1250000".
pub fn parse_number(s: &str) -> Option<f64> {
    let cleaned: String = s.trim().chars().filter(|c| *c != ',' && !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return Some(0.0);
    }
    cleaned.parse::<f64>().ok().filter(|f| f.is_finite())
}

/// Mã kế tiếp theo số lớn nhất đã dùng: SP0001, HD0001...
pub fn next_code(conn: &Connection, prefix: &str, table: &str, column: &str) -> rusqlite::Result<String> {
    let max: Option<i64> = conn.query_row(
        &format!("SELECT MAX(CAST(SUBSTR({column}, ?1) AS INTEGER)) FROM {table} WHERE {column} LIKE ?2"),
        rusqlite::params![prefix.chars().count() as i64 + 1, format!("{prefix}%")],
        |r| r.get(0),
    )?;
    Ok(format!("{prefix}{:04}", max.unwrap_or(0) + 1))
}

/// 1234567.4 -> "1,234,567" (giống '{:,.0f}'.format của Python).
pub fn format_money(value: f64) -> String {
    if !value.is_finite() {
        return "0".into();
    }
    let rounded = format!("{:.0}", value);
    let (sign, digits) = match rounded.strip_prefix('-') {
        Some(d) => ("-", d),
        None => ("", rounded.as_str()),
    };
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if out == "0" {
        return "0".into();
    }
    format!("{sign}{out}")
}

pub fn now_local() -> chrono::DateTime<chrono::Local> {
    chrono::Local::now()
}

/// Dạng input datetime-local: 2026-11-27T10:30
pub fn now_input() -> String {
    now_local().format("%Y-%m-%dT%H:%M").to_string()
}

pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money() {
        assert_eq!(format_money(0.0), "0");
        assert_eq!(format_money(999.0), "999");
        assert_eq!(format_money(1000.0), "1,000");
        assert_eq!(format_money(1234567.4), "1,234,567");
        assert_eq!(format_money(-1234.0), "-1,234");
        assert_eq!(format_money(-0.2), "0");
    }

    #[test]
    fn numbers() {
        assert_eq!(parse_number("1,250,000"), Some(1250000.0));
        assert_eq!(parse_number(""), Some(0.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(j_int(Some(&J::from("7"))), Some(7));
        assert_eq!(j_int(Some(&J::from(2.0))), Some(2));
    }
}

/// Ngày kiểu Việt Nam: "2026-11-28T09:10:00" -> "28/11/2026", có giờ -> "28/11/2026 09:10".
/// Chuỗi không đúng dạng ngày thì giữ nguyên.
pub fn vn_date(s: &str, with_time: bool) -> String {
    let (Some(y), Some(m), Some(d)) = (s.get(0..4), s.get(5..7), s.get(8..10)) else { return s.to_string() };
    let is_date = s.as_bytes()[4] == b'-'
        && s.as_bytes()[7] == b'-'
        && [y, m, d].iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()));
    if !is_date {
        return s.to_string();
    }
    let mut out = format!("{d}/{m}/{y}");
    if with_time {
        if let Some(hm) = s.get(11..16).filter(|hm| hm.as_bytes()[2] == b':') {
            out.push(' ');
            out.push_str(hm);
        }
    }
    out
}
