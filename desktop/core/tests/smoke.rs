//! Kiểm thử toàn bộ route trên bản sao dữ liệu (không bao giờ đụng file gốc).

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

struct Client {
    app: Router,
    cookies: Vec<(String, String)>,
    pub state: sma_core::AppState,
}

struct Resp {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: Vec<u8>,
}

impl Resp {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
    fn location(&self) -> String {
        self.headers.get(header::LOCATION).map(|v| v.to_str().unwrap().to_string()).unwrap_or_default()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sma-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

impl Client {
    fn new(data_dir: PathBuf) -> Self {
        Self::with_updater(data_dir, None)
    }

    fn with_updater(data_dir: PathBuf, updater: Option<std::sync::Arc<dyn sma_core::UpdateBackend>>) -> Self {
        let state = sma_core::init(sma_core::Config { data_dir, version: "9.9.9-test".into(), updater, window: None }).unwrap();
        Client { app: sma_core::router(state.clone()), cookies: Vec::new(), state }
    }

    fn csrf(&self) -> String {
        self.cookies.iter().find(|(k, _)| k == "sma_csrf").map(|(_, v)| v.clone()).unwrap_or_default()
    }

    async fn send(&mut self, mut req: Request<Body>) -> Resp {
        req.headers_mut().insert(header::HOST, "127.0.0.1:47391".parse().unwrap());
        if !self.cookies.is_empty() {
            let c = self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
            req.headers_mut().insert(header::COOKIE, c.parse().unwrap());
        }
        let resp = self.app.clone().oneshot(req).await.unwrap();
        for sc in resp.headers().get_all(header::SET_COOKIE) {
            let first = sc.to_str().unwrap().split(';').next().unwrap();
            let (k, v) = first.split_once('=').unwrap();
            self.cookies.retain(|(name, _)| name != k);
            if !v.is_empty() && !sc.to_str().unwrap().contains("Max-Age=0") {
                self.cookies.push((k.to_string(), v.to_string()));
            }
        }
        let status = resp.status();
        let headers = resp.headers().clone();
        let body = resp.into_body().collect().await.unwrap().to_bytes().to_vec();
        Resp { status, headers, body }
    }

    async fn get(&mut self, uri: &str) -> Resp {
        self.send(Request::get(uri).body(Body::empty()).unwrap()).await
    }

    async fn post_form(&mut self, uri: &str, fields: &[(&str, &str)]) -> Resp {
        let body = form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish();
        self.send(
            Request::post(uri)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
    }

    async fn post_json(&mut self, uri: &str, value: Value) -> Resp {
        let token = self.csrf();
        self.send(
            Request::post(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-csrf-token", token)
                .body(Body::from(value.to_string()))
                .unwrap(),
        )
        .await
    }

    fn stock(&self, id: i64) -> i64 {
        self.state.db().query_row("SELECT stock FROM products WHERE id=?", [id], |r| r.get(0)).unwrap()
    }
}

const PAGES: &[&str] = &["/dashboard", "/bills", "/products", "/products/add", "/analytics", "/backup", "/bills/create"];

#[tokio::test]
async fn full_flow_on_fresh_db() {
    let dir = temp_dir("fresh");
    let mut c = Client::new(dir.clone());

    // Mọi trang mở được, có phiên bản + modal cập nhật
    for p in PAGES {
        let r = c.get(p).await;
        assert_eq!(r.status, StatusCode::OK, "{p}: {}", r.text());
    }
    let home = c.get("/dashboard").await.text();
    assert!(home.contains("Phiên bản 9.9.9-test"));
    assert!(home.contains("update_modal"));
    assert!(home.contains(&c.csrf()), "CSRF token phải có trong trang");
    assert_eq!(c.get("/").await.location(), "/dashboard");
    assert_eq!(c.get("/static/css/app.css").await.status, StatusCode::OK);

    // Host lạ bị chặn (chống DNS rebinding)
    let evil = c
        .app
        .clone()
        .oneshot(Request::get("/dashboard").header(header::HOST, "evil.com").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(evil.status(), StatusCode::FORBIDDEN);

    // CSRF sai -> 400
    let bad = c.post_form("/products/add", &[("name", "X"), ("csrf_token", "sai")]).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);

    // Thêm sản phẩm + flash message
    let token = c.csrf();
    let r = c
        .post_form("/products/add", &[("name", "Sơn Dulux 5L"), ("category", "Nội thất"), ("unit", "Thùng"), ("unit_price", "1,250,000"), ("stock", "20"), ("csrf_token", &token)])
        .await;
    assert_eq!(r.status, StatusCode::FOUND);
    let list = c.get("/products").await.text();
    assert!(list.contains("Đã thêm sản phẩm SP0001."), "flash phải hiện");
    assert!(list.contains("Sơn Dulux 5L"));
    assert!(!c.get("/products").await.text().contains("Đã thêm sản phẩm"), "flash chỉ hiện 1 lần");
    c.post_form("/products/add", &[("name", "Bột trét"), ("unit_price", "300000"), ("csrf_token", &token)]).await;

    // API tìm sản phẩm
    let found = c.get("/products/api/search?q=Dulux").await.json();
    assert_eq!(found[0]["code"], "SP0001");
    assert_eq!(found[0]["unit_price"], 1250000.0);

    // Tạo hóa đơn: trừ kho, chiết khấu
    let bill = c
        .post_json(
            "/bills/create",
            json!({"buyer_name": "Anh Nam", "buyer_phone": "0901234567", "buyer_address": "Hà Nội", "discount_percent": "10",
                   "items": [{"product_id": 1, "product_code": "SP0001", "product_name": "Sơn Dulux 5L", "product_unit": "Thùng", "quantity": 2, "unit_price": 1250000},
                             {"product_id": "2", "product_code": "SP0002", "product_name": "Bột trét", "quantity": "3", "unit_price": "300000"}]}),
        )
        .await;
    assert_eq!(bill.status, StatusCode::OK, "{}", bill.text());
    let bill = bill.json();
    assert_eq!(bill["bill_code"], "HD0001");
    let bill_id = bill["bill_id"].as_i64().unwrap();
    assert_eq!(c.stock(1), 18);
    assert_eq!(c.stock(2), 7); // tồn mặc định 10

    // Lỗi nhập liệu trả JSON lỗi
    let e = c.post_json("/bills/create", json!({"buyer_name": "", "items": []})).await;
    assert_eq!(e.status, StatusCode::BAD_REQUEST);
    assert_eq!(e.json()["error"], "Tên người mua không được để trống.");
    let e = c.post_json("/bills/create", json!({"buyer_name": "A", "items": [{"product_id": 1, "quantity": 0}]})).await;
    assert_eq!(e.json()["error"], "Số lượng sản phẩm phải lớn hơn 0.");

    // Xem / in / tổng tiền định dạng
    let view = c.get(&format!("/bills/{bill_id}")).await.text();
    assert!(view.contains("3,060,000"), "3,400,000 - 10% = 3,060,000: {view}");
    assert!(view.contains("3,400,000"));
    let print = c.get(&format!("/bills/{bill_id}/print?autoprint=1")).await;
    assert_eq!(print.status, StatusCode::OK);
    assert!(print.text().contains("window.print"));

    // Sửa chiết khấu
    let r = c.post_form(&format!("/bills/{bill_id}/discount"), &[("discount_percent", "0"), ("csrf_token", &token)]).await;
    assert_eq!(r.location(), format!("/bills/{bill_id}"));
    let total: f64 = c.state.db().query_row("SELECT total_amount FROM bills WHERE id=?", [bill_id], |r| r.get(0)).unwrap();
    assert_eq!(total, 3_400_000.0);

    // Tạo lại từ hóa đơn cũ
    let reuse = c.get(&format!("/bills/create?reuse_from={bill_id}")).await.text();
    assert!(reuse.contains("Anh Nam"));

    // Theo khách hàng
    let s = c.get("/bills/customer-summary?phone=0901234567").await;
    assert_eq!(s.status, StatusCode::OK, "{}", s.text());
    assert!(s.text().contains("3,400,000"));
    assert_eq!(c.get(&format!("/bills/customer-summary?ids={bill_id}")).await.status, StatusCode::OK);
    assert_eq!(c.get("/bills/customer-invoices/print?phone=0901234567").await.status, StatusCode::OK);
    let none = c.get("/bills/customer-summary?phone=000").await;
    assert_eq!(none.location(), "/bills");

    // Tùy chọn in
    let opts = c.post_json("/bills/print-options", json!({"fontSize": "large", "hideFooter": true, "imageData": "http://x", "textData": {"a": " b "}})).await.json();
    assert_eq!(opts["options"]["fontSize"], "large");
    assert_eq!(opts["options"]["hideFooter"], true);
    assert_eq!(opts["options"]["imageData"], "");
    assert_eq!(c.get("/bills/print-options").await.json()["textData"]["a"], "b");
    let opts = c
        .post_json("/bills/print-options", json!({"colWidths": {"bill": [8, 300, -5, 20.123], "bad-key": [1], "x": ["a"]}}))
        .await
        .json();
    assert_eq!(opts["options"]["colWidths"], json!({"bill": [8.0, 100.0, 1.0, 20.12]}));
    // Không gửi colWidths -> giữ giá trị đã lưu
    c.post_json("/bills/print-options", json!({"fontSize": "small"})).await;
    assert_eq!(c.get("/bills/print-options").await.json()["colWidths"]["bill"][0], 8.0);

    // Excel
    for url in ["/products/export", "/bills/export", &format!("/bills/{bill_id}/excel")] {
        let r = c.get(url).await;
        assert_eq!(r.status, StatusCode::OK, "{url}");
        assert!(r.headers.get(header::CONTENT_DISPOSITION).unwrap().to_str().unwrap().contains(".xlsx"));
        assert_eq!(&r.body[..2], b"PK", "{url} phải là file xlsx");
    }

    // Không xóa được sản phẩm đã nằm trong hóa đơn
    c.post_form("/products/delete/1", &[("csrf_token", &token)]).await;
    assert!(c.get("/products").await.text().contains("Không thể xóa sản phẩm đã có trong hóa đơn."));

    // Xóa hóa đơn -> hoàn kho
    c.post_form(&format!("/bills/delete/{bill_id}"), &[("csrf_token", &token)]).await;
    assert_eq!(c.stock(1), 20);
    assert_eq!(c.stock(2), 10);

    // Mã không bị trùng sau khi xóa bản ghi cuối
    let b2 = c.post_json("/bills/create", json!({"buyer_name": "B", "items": [{"product_id": 1, "quantity": 1, "unit_price": 1}]})).await.json();
    assert_eq!(b2["bill_code"], "HD0001"); // HD0001 đã xóa nên dùng lại được, không trùng

    // Sao lưu: tạo .xlsx + .db
    let r = c.post_form("/backup/run", &[("csrf_token", &token)]).await;
    assert_eq!(r.status, StatusCode::FOUND);
    let page = c.get("/backup").await.text();
    assert!(page.contains("Sao lưu thành công"), "{page}");
    let backups: Vec<_> = std::fs::read_dir(dir.join("backup")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(backups.iter().any(|n| n.ends_with(".xlsx")));
    let db_backup = backups.iter().find(|n| n.ends_with(".db")).unwrap().clone();
    assert_eq!(c.get(&format!("/backup/download/{db_backup}")).await.status, StatusCode::OK);
    assert_eq!(c.get("/backup/download/..%2Fminhanh.db").await.location(), "/backup");

    // Khôi phục: thêm dữ liệu rồi khôi phục về bản sao lưu -> dữ liệu mới biến mất
    c.post_form("/products/add", &[("name", "Sẽ bị khôi phục mất"), ("csrf_token", &token)]).await;
    let r = c.post_form(&format!("/backup/restore/{db_backup}"), &[("csrf_token", &token)]).await;
    assert_eq!(r.status, StatusCode::FOUND);
    let after = c.get("/backup").await.text();
    assert!(after.contains("Đã khôi phục"), "{after}");
    assert!(!c.get("/products").await.text().contains("Sẽ bị khôi phục mất"));

    // Cập nhật: bản không có updater báo không hỗ trợ
    let chk = c.get("/update/check").await.json();
    assert_eq!(chk["supported"], false);
    assert_eq!(chk["current"], "9.9.9-test");

    let _ = std::fs::remove_dir_all(dir);
}

/// Mở được DB tạo bởi bản Python cũ (schema gốc, chưa migrate), hiển thị đúng dữ liệu.
/// File mẫu: tests/fixtures/legacy_python.db (tạo từ SCHEMA_SQL của app/database.py trước khi gỡ bản Python).
#[tokio::test]
async fn opens_legacy_python_db() {
    let legacy = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legacy_python.db");
    let dir = temp_dir("legacy");
    std::fs::copy(&legacy, dir.join("minhanh.db")).unwrap();
    let mut c = Client::new(dir.clone());

    let (products, bills): (i64, i64) = {
        let db = c.state.db();
        (
            db.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0)).unwrap(),
            db.query_row("SELECT COUNT(*) FROM bills", [], |r| r.get(0)).unwrap(),
        )
    };
    assert_eq!((products, bills), (3, 2), "dữ liệu trong DB mẫu của bản Python");
    for p in PAGES {
        let r = c.get(p).await;
        assert_eq!(r.status, StatusCode::OK, "{p}: {}", r.text());
    }
    let ids: Vec<i64> = {
        let db = c.state.db();
        let mut st = db.prepare("SELECT id FROM bills").unwrap();
        let v = st.query_map([], |r| r.get(0)).unwrap().flatten().collect();
        v
    };
    for id in &ids {
        for suffix in ["", "/print", "/excel"] {
            let r = c.get(&format!("/bills/{id}{suffix}")).await;
            assert_eq!(r.status, StatusCode::OK, "/bills/{id}{suffix}: {}", r.text());
        }
    }
    if !ids.is_empty() {
        let joined = ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        assert_eq!(c.get(&format!("/bills/customer-summary?ids={joined}")).await.status, StatusCode::OK);
        assert_eq!(c.get(&format!("/bills/customer-invoices/print?ids={joined}")).await.status, StatusCode::OK);
    }
    let v: i64 = c.state.db().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, sma_core::db::SCHEMA_VERSION);

    // Nhập file DB cũ vào một app mới tinh qua trang Sao lưu
    let dir2 = temp_dir("import");
    let mut fresh = Client::new(dir2.clone());
    fresh.get("/backup").await;
    let token = fresh.csrf();
    let bytes = std::fs::read(&legacy).unwrap();
    let boundary = "XBOUNDARYX";
    let mut body = Vec::new();
    body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{token}\r\n").as_bytes());
    body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"db_file\"; filename=\"minhanh.db\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend(&bytes);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let r = fresh
        .send(
            Request::post("/backup/import")
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(body))
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::FOUND);
    let page = fresh.get("/backup").await.text();
    assert!(page.contains("Đã nhập dữ liệu"), "{page}");
    let n: i64 = fresh.state.db().query_row("SELECT COUNT(*) FROM bills", [], |r| r.get(0)).unwrap();
    assert_eq!(n, bills);

    // File rác bị từ chối, dữ liệu giữ nguyên
    let mut junk = Vec::new();
    junk.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{token}\r\n").as_bytes());
    junk.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"db_file\"; filename=\"x.db\"\r\n\r\nkhong phai sqlite\r\n--{boundary}--\r\n").as_bytes());
    fresh
        .send(
            Request::post("/backup/import")
                .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
                .body(Body::from(junk))
                .unwrap(),
        )
        .await;
    assert!(fresh.get("/backup").await.text().contains("Không nhập được dữ liệu"));
    let n2: i64 = fresh.state.db().query_row("SELECT COUNT(*) FROM bills", [], |r| r.get(0)).unwrap();
    assert_eq!(n2, bills);

    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}


// ---------------------------------------------------------------- Các lỗi từ code review

/// Bộ cập nhật giả: tải được nhưng cài thất bại.
struct FailingUpdater;
impl sma_core::UpdateBackend for FailingUpdater {
    fn check(&self) -> sma_core::BoxFut<'_, Result<Option<sma_core::UpdateInfo>, String>> {
        Box::pin(async { Ok(Some(sma_core::UpdateInfo { version: "10.0.0".into(), notes: String::new() })) })
    }
    fn download(&self) -> sma_core::BoxFut<'_, Result<String, String>> {
        Box::pin(async { Ok("10.0.0".into()) })
    }
    fn install(&self) -> sma_core::BoxFut<'_, Result<(), String>> {
        Box::pin(async { Err("không ghi được file".into()) })
    }
}

#[tokio::test]
async fn update_install_error_is_not_swallowed() {
    let dir = temp_dir("upd");
    let mut c = Client::with_updater(dir.clone(), Some(std::sync::Arc::new(FailingUpdater)));
    c.get("/dashboard").await;
    let r = c.post_json("/update/apply", json!({})).await.json();
    assert_eq!(r["ok"], true);
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    // Đọc nhiều lần vẫn thấy lỗi (trước đây lần đọc đầu đã xóa mất)
    for _ in 0..2 {
        let chk = c.get("/update/check").await.json();
        assert!(chk["error"].as_str().unwrap_or("").contains("Cài bản cập nhật thất bại"), "{chk}");
        assert_eq!(chk["current"], "9.9.9-test");
    }
    // Có bản sao lưu trước khi cập nhật
    assert!(std::fs::read_dir(dir.join("backup")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("truoc_cap_nhat_")));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn stock_restore_matches_what_was_deducted() {
    let dir = temp_dir("stock");
    let mut c = Client::new(dir.clone());
    c.get("/products").await;
    let t = c.csrf();
    c.post_form("/products/add", &[("name", "Sơn A"), ("unit_price", "100"), ("stock", "3"), ("csrf_token", &t)]).await;

    // Bán 10 khi kho chỉ còn 3 -> kho về 0, xóa hóa đơn -> kho trở lại 3 (không phải 10)
    let b = c.post_json("/bills/create", json!({"buyer_name": "A", "items": [{"product_id": 1, "quantity": 10, "unit_price": 100}]})).await.json();
    assert_eq!(c.stock(1), 0);
    c.post_form(&format!("/bills/delete/{}", b["bill_id"]), &[("csrf_token", &t)]).await;
    assert_eq!(c.stock(1), 3);

    // Dòng hóa đơn cũ (trước v2, stock_deducted = NULL) vẫn hoàn kho theo số lượng
    let b = c.post_json("/bills/create", json!({"buyer_name": "B", "items": [{"product_id": 1, "quantity": 2, "unit_price": 100}]})).await.json();
    c.state.db().execute("UPDATE bill_items SET stock_deducted = NULL", []).unwrap();
    assert_eq!(c.stock(1), 1);
    c.post_form(&format!("/bills/delete/{}", b["bill_id"]), &[("csrf_token", &t)]).await;
    assert_eq!(c.stock(1), 3);

    // Xóa hóa đơn không tồn tại -> báo lỗi, không báo thành công
    c.get("/bills").await; // hiển thị hết thông báo của các lần xóa trước
    c.post_form("/bills/delete/999", &[("csrf_token", &t)]).await;
    let page = c.get("/bills").await.text();
    assert!(page.contains("Hóa đơn không tồn tại"), "{page}");
    assert!(!page.contains("Đã xóa hóa đơn"));
    c.post_form("/products/delete/999", &[("csrf_token", &t)]).await;
    assert!(c.get("/products").await.text().contains("Sản phẩm không tồn tại"));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn editing_product_with_blank_stock_keeps_stock() {
    let dir = temp_dir("edit");
    let mut c = Client::new(dir.clone());
    c.get("/products").await;
    let t = c.csrf();
    c.post_form("/products/add", &[("name", "Sơn B"), ("unit_price", "100"), ("stock", "250"), ("csrf_token", &t)]).await;
    c.post_form("/products/edit/1", &[("name", "Sơn B mới"), ("unit_price", "100"), ("stock", ""), ("csrf_token", &t)]).await;
    assert_eq!(c.stock(1), 250);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn backups_never_collide_and_delete_removes_db_copy() {
    let dir = temp_dir("bk");
    let mut c = Client::new(dir.clone());
    c.get("/backup").await;
    let t = c.csrf();
    c.post_form("/backup/run", &[("csrf_token", &t)]).await;
    c.post_form("/backup/run", &[("csrf_token", &t)]).await;
    let names: Vec<String> = {
        let db = c.state.db();
        let mut st = db.prepare("SELECT filename FROM backup_log ORDER BY id").unwrap();
        let v = st.query_map([], |r| r.get(0)).unwrap().flatten().collect();
        v
    };
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "2 lần sao lưu liền nhau phải khác tên");
    for n in &names {
        assert!(dir.join("backup").join(n).exists());
        assert!(dir.join("backup").join(n.replace(".xlsx", ".db")).exists());
    }
    let id: i64 = c.state.db().query_row("SELECT id FROM backup_log ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    c.post_form(&format!("/backup/delete/{id}"), &[("csrf_token", &t)]).await;
    assert!(!dir.join("backup").join(&names[0]).exists());
    assert!(!dir.join("backup").join(names[0].replace(".xlsx", ".db")).exists(), "file .db đi kèm phải bị xóa");
    assert!(dir.join("backup").join(&names[1]).exists(), "bản còn lại không bị ảnh hưởng");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn interrupted_upload_reports_real_error() {
    let dir = temp_dir("upload");
    let mut c = Client::new(dir.clone());
    c.get("/backup").await;
    let t = c.csrf();
    // Body multipart bị cắt ngang (không có boundary kết thúc)
    let body = format!("--B\r\nContent-Disposition: form-data; name=\"csrf_token\"\r\n\r\n{t}\r\n--B\r\nContent-Disposition: form-data; name=\"db_file\"; filename=\"x.db\"\r\n\r\nSQLite format 3 ...");
    let r = c
        .send(Request::post("/backup/import").header(header::CONTENT_TYPE, "multipart/form-data; boundary=B").body(Body::from(body)).unwrap())
        .await;
    assert_eq!(r.status, StatusCode::FOUND, "không được trả trang lỗi CSRF: {}", r.text());
    let page = c.get("/backup").await.text();
    assert!(page.contains("Tải file lên thất bại"), "{page}");
    let _ = std::fs::remove_dir_all(dir);
}
