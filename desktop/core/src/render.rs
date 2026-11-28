//! Render template Jinja (minijinja) với các hàm giống Flask: url_for, session, request, flashes.

use std::collections::HashMap;

use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use minijinja::value::{Kwargs, Value};
use minijinja::{context, Environment, Error, ErrorKind};
use rust_embed::RustEmbed;

use crate::error::HResult;
use crate::session::Session;
use crate::state::AppState;

#[derive(RustEmbed)]
#[folder = "templates/"]
struct Templates;

#[derive(RustEmbed)]
#[folder = "static/"]
pub struct Static;

/// Tên endpoint (giống Flask) -> đường dẫn. `{x}` lấy từ tham số, còn lại thành query string.
const ROUTES: &[(&str, &str)] = &[
    ("dashboard.index", "/dashboard"),
    ("products.index", "/products"),
    ("products.add", "/products/add"),
    ("products.edit", "/products/edit/{product_id}"),
    ("products.delete", "/products/delete/{product_id}"),
    ("products.search_api", "/products/api/search"),
    ("products.export_excel", "/products/export"),
    ("bills.index", "/bills"),
    ("bills.create", "/bills/create"),
    ("bills.detail", "/bills/{bill_id}"),
    ("bills.print_bill", "/bills/{bill_id}/print"),
    ("bills.update_discount", "/bills/{bill_id}/discount"),
    ("bills.customer_summary", "/bills/customer-summary"),
    ("bills.print_customer_invoices", "/bills/customer-invoices/print"),
    ("bills.delete", "/bills/delete/{bill_id}"),
    ("bills.export_excel", "/bills/export"),
    ("bills.export_detail_excel", "/bills/{bill_id}/excel"),
    ("bills.print_options", "/bills/print-options"),
    ("analytics.index", "/analytics"),
    ("backup.index", "/backup"),
    ("backup.run", "/backup/run"),
    ("backup.download", "/backup/download/{filename}"),
    ("backup.delete", "/backup/delete/{backup_id}"),
    ("backup.import_db", "/backup/import"),
    ("backup.restore", "/backup/restore/{filename}"),
    ("settings.ui", "/settings/ui"),
    ("update.check", "/update/check"),
    ("update.apply", "/update/apply"),
    ("static", "/static/{filename}"),
];

fn encode(s: &str) -> String {
    form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn value_to_param(v: &Value) -> Option<String> {
    if v.is_undefined() || v.is_none() {
        return None;
    }
    Some(match v.as_str() {
        Some(s) => s.to_string(),
        None => v.to_string(),
    })
}

fn url_for(endpoint: &str, kwargs: Kwargs) -> Result<String, Error> {
    let pattern = ROUTES
        .iter()
        .find(|(name, _)| *name == endpoint)
        .map(|(_, p)| *p)
        .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, format!("url_for: không có endpoint {endpoint}")))?;

    let mut path = pattern.to_string();
    let mut query: Vec<(String, String)> = Vec::new();
    let keys: Vec<String> = kwargs.args().map(|k| k.to_string()).collect();
    for key in keys {
        let value: Value = kwargs.get(&key)?;
        let placeholder = format!("{{{key}}}");
        if path.contains(&placeholder) {
            let raw = value_to_param(&value).unwrap_or_default();
            // static: giữ dấu "/" trong filename
            let seg = if endpoint == "static" {
                raw.split('/').map(encode).collect::<Vec<_>>().join("/")
            } else {
                encode(&raw)
            };
            path = path.replace(&placeholder, &seg);
        } else if let Some(v) = value_to_param(&value) {
            query.push((key, v));
        }
    }
    if path.contains('{') {
        return Err(Error::new(ErrorKind::InvalidOperation, format!("url_for({endpoint}): thiếu tham số")));
    }
    if !query.is_empty() {
        let qs = form_urlencoded::Serializer::new(String::new()).extend_pairs(query).finish();
        path.push('?');
        path.push_str(&qs);
    }
    Ok(path)
}

fn money(value: Value) -> String {
    let n = f64::try_from(value.clone())
        .ok()
        .or_else(|| i64::try_from(value.clone()).ok().map(|i| i as f64))
        .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()))
        .unwrap_or(0.0);
    crate::util::format_money(n)
}

/// Filter `vndate`: "2026-11-28T09:10:00" -> "28/11/2026", `vndate(true)` -> "28/11/2026 09:10".
fn vndate(value: Value, with_time: Option<bool>) -> String {
    if value.is_undefined() || value.is_none() {
        return String::new();
    }
    let s = value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string());
    crate::util::vn_date(&s, with_time.unwrap_or(false))
}

pub fn build_env() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_loader(|name| {
        Ok(Templates::get(name).map(|f| String::from_utf8_lossy(&f.data).into_owned()))
    });
    // Cho phép cú pháp kiểu Python: dict.get(...), str.upper()...
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    env.add_filter("money", money);
    env.add_filter("vndate", vndate);
    env.add_function("url_for", url_for);
    // Escape HTML giống Jinja/MarkupSafe (không đổi "/" thành &#x2f;)
    env.set_formatter(|out, state, value| {
        if state.auto_escape() == minijinja::AutoEscape::None || value.is_safe() {
            return minijinja::escape_formatter(out, state, value);
        }
        let text = if value.is_undefined() { String::new() } else { value.to_string() };
        out.write_str(&crate::util::html_escape(&text)).map_err(Error::from)
    });
    env
}

/// Thông tin request cho template (`request.endpoint`, `request.args`).
pub struct Page<'a> {
    pub state: &'a AppState,
    pub session: &'a Session,
    pub endpoint: &'static str,
    pub args: &'a HashMap<String, String>,
}

impl Page<'_> {
    pub fn render(&self, template: &str, ctx: Value) -> HResult {
        let tmpl = self.state.env.get_template(template)?;
        let base = context! {
            session => context! { _csrf_token => self.session.csrf_token() },
            request => context! { endpoint => self.endpoint, args => self.args },
            flashes => self.session.take_flashes(),
            today => crate::util::now_local().format("%d/%m/%Y").to_string(),
            now => crate::util::now_input(),
            app_version => &self.state.version,
            ui_prefs => self.state.ui_prefs(),
            native_zoom => self.state.window.is_some(),
        };
        let html = tmpl.render(context! { ..ctx, ..base })?;
        Ok(Html(html).into_response())
    }
}

/// Phục vụ file tĩnh đã nhúng trong file chạy.
pub fn static_file(path: &str) -> Response {
    match Static::get(path) {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            (
                [
                    (header::CONTENT_TYPE, mime.as_ref().to_string()),
                    (header::CACHE_CONTROL, "no-cache".to_string()),
                ],
                file.data.into_owned(),
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}

/// Redirect 302 giống Flask.
pub fn redirect(to: &str) -> Response {
    (StatusCode::FOUND, [(header::LOCATION, to.to_string())]).into_response()
}

/// Tạo URL từ endpoint trong code Rust.
pub fn url(endpoint: &str, params: &[(&str, &str)]) -> String {
    let mut path = ROUTES
        .iter()
        .find(|(name, _)| *name == endpoint)
        .map(|(_, p)| p.to_string())
        .unwrap_or_else(|| "/".into());
    let mut query = Vec::new();
    for (k, v) in params {
        let placeholder = format!("{{{k}}}");
        if path.contains(&placeholder) {
            path = path.replace(&placeholder, &encode(v));
        } else {
            query.push((*k, *v));
        }
    }
    if !query.is_empty() {
        path.push('?');
        path.push_str(&form_urlencoded::Serializer::new(String::new()).extend_pairs(query).finish());
    }
    path
}

/// Phản hồi file tải xuống (Excel, backup).
pub fn attachment(bytes: Vec<u8>, filename: &str, content_type: &str) -> Response {
    let disposition = format!(
        "attachment; filename=\"{}\"; filename*=UTF-8''{}",
        filename.replace('"', ""),
        encode(filename).replace('+', "%20")
    );
    (
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        bytes,
    )
        .into_response()
}

pub const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vndate_formats_day_month_year() {
        let v = |s: &str| Value::from(s);
        assert_eq!(vndate(v("2026-11-28T09:10:00"), None), "28/11/2026");
        assert_eq!(vndate(v("2026-11-28T09:10:00"), Some(true)), "28/11/2026 09:10");
        assert_eq!(vndate(v("2026-07-04 21:13"), Some(true)), "04/07/2026 21:13");
        assert_eq!(vndate(v("2026-07-04"), Some(true)), "04/07/2026");
        assert_eq!(vndate(v("hôm nay"), None), "hôm nay");
        assert_eq!(vndate(Value::from(()), None), "");
    }
}
