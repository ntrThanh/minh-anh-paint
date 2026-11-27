//! Phiên làm việc không lưu trạng thái trên server:
//! - CSRF: token ngẫu nhiên trong cookie `sma_csrf` (HttpOnly, SameSite=Strict), form/header phải gửi lại đúng token.
//!   Vì nằm trong cookie nên vẫn hợp lệ sau khi app khởi động lại / cập nhật.
//! - Flash message: cookie `sma_flash` sống tới lần render trang kế tiếp.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::Request;
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use rand::RngCore;

const CSRF_COOKIE: &str = "sma_csrf";
const FLASH_COOKIE: &str = "sma_flash";

#[derive(Default)]
struct Data {
    csrf: String,
    csrf_is_new: bool,
    incoming: Vec<(String, String)>,
    consumed: bool,
    outgoing: Vec<(String, String)>,
}

#[derive(Clone, Default)]
pub struct Session(Arc<Mutex<Data>>);

impl Session {
    fn lock(&self) -> std::sync::MutexGuard<'_, Data> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn csrf_token(&self) -> String {
        self.lock().csrf.clone()
    }

    pub fn flash(&self, category: &str, message: impl Into<String>) {
        self.lock().outgoing.push((category.to_string(), message.into()));
    }

    /// Lấy thông báo để hiển thị (giống get_flashed_messages của Flask).
    pub fn take_flashes(&self) -> Vec<(String, String)> {
        let mut d = self.lock();
        d.consumed = true;
        let mut all = std::mem::take(&mut d.incoming);
        all.append(&mut d.outgoing);
        all
    }

    pub fn check_csrf(&self, token: Option<&str>) -> Result<(), Response> {
        let expected = self.csrf_token();
        match token {
            Some(t) if !t.is_empty() && constant_eq(t.as_bytes(), expected.as_bytes()) => Ok(()),
            _ => Err((StatusCode::BAD_REQUEST, "CSRF token không hợp lệ.").into_response()),
        }
    }

    /// Token từ header X-CSRF-Token (dùng cho fetch JSON).
    pub fn check_csrf_header(&self, headers: &axum::http::HeaderMap) -> Result<(), Response> {
        self.check_csrf(headers.get("x-csrf-token").and_then(|v| v.to_str().ok()))
    }

    /// Token từ field `csrf_token` của form.
    pub fn check_csrf_form(&self, form: &HashMap<String, String>) -> Result<(), Response> {
        self.check_csrf(form.get("csrf_token").map(String::as_str))
    }
}

fn constant_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn new_token() -> String {
    let mut buf = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut buf);
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn parse_cookies(req: &Request) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for value in req.headers().get_all(header::COOKIE) {
        if let Ok(s) = value.to_str() {
            for part in s.split(';') {
                if let Some((k, v)) = part.trim().split_once('=') {
                    map.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
        }
    }
    map
}

fn encode_flashes(items: &[(String, String)]) -> String {
    let json = serde_json::to_string(items).unwrap_or_else(|_| "[]".into());
    form_urlencoded::byte_serialize(json.as_bytes()).collect()
}

fn decode_flashes(raw: &str) -> Vec<(String, String)> {
    let decoded: String = form_urlencoded::parse(format!("v={raw}").as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    serde_json::from_str(&decoded).unwrap_or_default()
}

pub async fn layer(mut req: Request, next: Next) -> Response {
    // File tĩnh không đụng tới thông báo để tránh hiển thị lặp.
    let is_static = req.uri().path().starts_with("/static/");
    let cookies = parse_cookies(&req);
    let existing = cookies
        .get(CSRF_COOKIE)
        .filter(|t| t.len() == 64 && t.chars().all(|c| c.is_ascii_hexdigit()))
        .cloned();
    let incoming = if is_static {
        Vec::new()
    } else {
        cookies.get(FLASH_COOKIE).map(|s| decode_flashes(s)).unwrap_or_default()
    };
    let had_incoming = !incoming.is_empty();

    let session = Session(Arc::new(Mutex::new(Data {
        csrf_is_new: existing.is_none(),
        csrf: existing.unwrap_or_else(new_token),
        incoming,
        ..Default::default()
    })));
    req.extensions_mut().insert(session.clone());

    let mut resp = next.run(req).await;

    let mut d = session.lock();
    let headers = resp.headers_mut();
    if d.csrf_is_new {
        let c = format!("{CSRF_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000", d.csrf);
        if let Ok(v) = HeaderValue::from_str(&c) {
            headers.append(header::SET_COOKIE, v);
        }
    }
    // Thông báo chưa hiển thị thì giữ lại cho trang sau.
    let mut pending = Vec::new();
    if !d.consumed {
        pending.append(&mut d.incoming);
    }
    pending.append(&mut d.outgoing);
    let cookie = if !pending.is_empty() {
        Some(format!("{FLASH_COOKIE}={}; Path=/; HttpOnly; SameSite=Lax", encode_flashes(&pending)))
    } else if had_incoming {
        Some(format!("{FLASH_COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0"))
    } else {
        None
    };
    if let Some(c) = cookie.and_then(|c| HeaderValue::from_str(&c).ok()) {
        headers.append(header::SET_COOKIE, c);
    }
    resp
}
