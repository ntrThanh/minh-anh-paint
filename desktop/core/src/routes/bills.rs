use std::collections::{BTreeSet, HashMap};

use axum::body::Bytes;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::Extension;
use minijinja::context;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde_json::{json, Map, Value as J};

use crate::db::{query, query_one, Row, RowExt};
use crate::error::HResult;
use crate::render::{redirect, url, Page};
use crate::services::export;
use crate::session::Session;
use crate::state::AppState;
use crate::util::{j_float, j_int, j_str, next_code, now_input, parse_number, sanitize};

type Args = Query<HashMap<String, String>>;
type FormData = Form<HashMap<String, String>>;

const DEFAULT_SELLER: &str = "Sơn Minh Anh";

fn arg(args: &HashMap<String, String>, key: &str) -> String {
    sanitize(args.get(key).map(String::as_str))
}

fn json_error(msg: &str) -> Response {
    (StatusCode::BAD_REQUEST, Json(json!({ "error": msg }))).into_response()
}

fn to_bills_index(sess: &Session, msg: &str) -> Response {
    sess.flash("error", msg);
    redirect(&url("bills.index", &[]))
}

// ---------------------------------------------------------------- Danh sách

pub async fn index(State(st): State<AppState>, Extension(sess): Extension<Session>, Query(args): Args) -> HResult {
    let search = arg(&args, "q");
    let date_from = arg(&args, "date_from");
    let date_to = arg(&args, "date_to");
    let seller = arg(&args, "seller");

    let mut sql = String::from("SELECT * FROM bills WHERE 1=1");
    let mut values: Vec<String> = Vec::new();
    if !search.is_empty() {
        sql.push_str(" AND (code LIKE ? OR buyer_name LIKE ? OR buyer_phone LIKE ? OR buyer_address LIKE ?)");
        let like = format!("%{search}%");
        values.extend(std::iter::repeat(like).take(4));
    }
    if !date_from.is_empty() {
        sql.push_str(" AND DATE(sale_date) >= ?");
        values.push(date_from.clone());
    }
    if !date_to.is_empty() {
        sql.push_str(" AND DATE(sale_date) <= ?");
        values.push(date_to.clone());
    }
    if !seller.is_empty() {
        sql.push_str(" AND seller_name LIKE ?");
        values.push(format!("%{seller}%"));
    }
    sql.push_str(" ORDER BY id DESC");
    let bills = query(&st.db(), &sql, params_from_iter(values))?;

    Page { state: &st, session: &sess, endpoint: "bills.index", args: &args }
        .render("bills.html", context! { bills, search, date_from, date_to, seller })
}

// ---------------------------------------------------------------- Tạo hóa đơn

struct NewItem {
    product_id: i64,
    product_code: String,
    product_name: String,
    product_unit: String,
    quantity: i64,
    unit_price: f64,
    subtotal: f64,
}

fn parse_items(items: &[J]) -> Result<Vec<NewItem>, &'static str> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let obj = item.as_object().ok_or("Thông tin sản phẩm không hợp lệ.")?;
        let product_id = j_int(obj.get("product_id")).ok_or("Thông tin sản phẩm không hợp lệ.")?;
        let quantity = match obj.get("quantity") {
            None | Some(J::Null) => 0,
            v => j_int(v).ok_or("Thông tin sản phẩm không hợp lệ.")?,
        };
        let unit_price = match obj.get("unit_price") {
            None | Some(J::Null) => 0.0,
            v => j_float(v).ok_or("Thông tin sản phẩm không hợp lệ.")?,
        };
        if quantity <= 0 {
            return Err("Số lượng sản phẩm phải lớn hơn 0.");
        }
        if unit_price < 0.0 {
            return Err("Đơn giá sản phẩm không hợp lệ.");
        }
        out.push(NewItem {
            product_id,
            product_code: j_str(obj.get("product_code")),
            product_name: j_str(obj.get("product_name")),
            product_unit: j_str(obj.get("product_unit")),
            quantity,
            unit_price,
            subtotal: quantity as f64 * unit_price,
        });
    }
    Ok(out)
}

pub async fn create(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    headers: HeaderMap,
    body: Bytes,
) -> HResult {
    if let Err(r) = sess.check_csrf_header(&headers) {
        return Ok(r);
    }
    let data: Map<String, J> = serde_json::from_slice::<J>(&body)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();

    let buyer_name = j_str(data.get("buyer_name"));
    let buyer_phone = j_str(data.get("buyer_phone"));
    let buyer_address = j_str(data.get("buyer_address"));
    let seller_name = Some(j_str(data.get("seller_name"))).filter(|s| !s.is_empty()).unwrap_or(DEFAULT_SELLER.into());
    let sale_date = Some(j_str(data.get("sale_date"))).filter(|s| !s.is_empty()).unwrap_or_else(now_input);
    let discount_percent = match data.get("discount_percent") {
        None | Some(J::Null) => 0.0,
        Some(J::String(s)) if s.trim().is_empty() => 0.0,
        v => match j_float(v) {
            Some(f) => f.clamp(0.0, 100.0),
            None => return Ok(json_error("Chiết khấu không hợp lệ.")),
        },
    };

    if buyer_name.is_empty() {
        return Ok(json_error("Tên người mua không được để trống."));
    }
    let raw_items = data.get("items").and_then(J::as_array).cloned().unwrap_or_default();
    if raw_items.is_empty() {
        return Ok(json_error("Cần ít nhất 1 sản phẩm trong hóa đơn."));
    }
    let items = match parse_items(&raw_items) {
        Ok(i) => i,
        Err(msg) => return Ok(json_error(msg)),
    };

    let subtotal_amount: f64 = items.iter().map(|i| i.subtotal).sum();
    let discount_amount = subtotal_amount * discount_percent / 100.0;
    let total_amount = (subtotal_amount - discount_amount).max(0.0);

    // Hóa đơn + chi tiết + trừ kho trong MỘT giao dịch: lỗi giữa chừng thì không lưu gì.
    let mut conn = st.db();
    let tx = conn.transaction()?;
    let bill_code = next_code(&tx, "HD", "bills", "code")?;
    tx.execute(
        "INSERT INTO bills (code, buyer_name, buyer_phone, buyer_address, subtotal_amount, discount_percent,
            discount_amount, total_amount, seller_name, sale_date, created_by)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
        params![
            bill_code, buyer_name, buyer_phone, buyer_address, subtotal_amount, discount_percent,
            discount_amount, total_amount, seller_name, sale_date
        ],
    )?;
    let bill_id = tx.last_insert_rowid();
    for item in &items {
        // Kho không đủ thì chỉ trừ phần đang có (kho không âm); ghi lại số đã trừ
        // để khi xóa hóa đơn hoàn kho đúng bằng số đó.
        let stock: Option<i64> = tx
            .query_row("SELECT COALESCE(stock, 0) FROM products WHERE id=?", [item.product_id], |r| r.get(0))
            .optional()?;
        let deducted = stock.map(|s| item.quantity.min(s.max(0))).unwrap_or(0);
        let inserted = tx.execute(
            "INSERT INTO bill_items (bill_id, product_id, product_code, product_name, product_unit, quantity, unit_price, subtotal, stock_deducted)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                bill_id, item.product_id, item.product_code, item.product_name, item.product_unit,
                item.quantity, item.unit_price, item.subtotal, deducted
            ],
        );
        if let Err(rusqlite::Error::SqliteFailure(e, _)) = &inserted {
            if e.code == rusqlite::ErrorCode::ConstraintViolation {
                return Ok(json_error("Sản phẩm trong hóa đơn không còn tồn tại."));
            }
        }
        inserted?;
        tx.execute(
            "UPDATE products SET stock = COALESCE(stock, 0) - ? WHERE id=?",
            params![deducted, item.product_id],
        )?;
    }
    tx.commit()?;
    Ok(Json(json!({ "success": true, "bill_id": bill_id, "bill_code": bill_code })).into_response())
}

pub async fn create_form(State(st): State<AppState>, Extension(sess): Extension<Session>, Query(args): Args) -> HResult {
    let mut reuse_bill_data: Option<J> = None;
    if let Some(reuse_from) = args.get("reuse_from").and_then(|s| s.trim().parse::<i64>().ok()) {
        let conn = st.db();
        match query_one(&conn, "SELECT * FROM bills WHERE id=?", [reuse_from])? {
            Some(bill) => {
                let items = query(
                    &conn,
                    "SELECT bi.product_id, bi.product_code, bi.product_name, bi.product_unit, bi.quantity,
                            bi.unit_price, bi.subtotal, COALESCE(p.stock, 0) AS stock
                     FROM bill_items bi LEFT JOIN products p ON p.id = bi.product_id
                     WHERE bi.bill_id=? ORDER BY bi.id",
                    [reuse_from],
                )?;
                reuse_bill_data = Some(json!({
                    "source_code": bill.str("code"),
                    "buyer_name": bill.str("buyer_name"),
                    "buyer_phone": bill.str("buyer_phone"),
                    "buyer_address": bill.str("buyer_address"),
                    "seller_name": bill.str("seller_name"),
                    "discount_percent": bill.f64("discount_percent"),
                    "items": items,
                }));
            }
            None => sess.flash("error", "Hóa đơn mẫu không tồn tại."),
        }
    }
    Page { state: &st, session: &sess, endpoint: "bills.create", args: &args }.render(
        "create_bill.html",
        context! { seller_name => DEFAULT_SELLER, reuse_bill_data },
    )
}

// ---------------------------------------------------------------- Xem / in / chiết khấu / xóa

fn load_bill(conn: &Connection, id: i64) -> rusqlite::Result<Option<(Row, Vec<Row>)>> {
    let Some(bill) = query_one(conn, "SELECT * FROM bills WHERE id=?", [id])? else {
        return Ok(None);
    };
    let items = query(conn, "SELECT * FROM bill_items WHERE bill_id=? ORDER BY id", [id])?;
    Ok(Some((bill, items)))
}

async fn show(st: AppState, sess: Session, id: i64, args: HashMap<String, String>, endpoint: &'static str, tmpl: &str) -> HResult {
    let loaded = load_bill(&st.db(), id)?;
    match loaded {
        Some((bill, items)) => Page { state: &st, session: &sess, endpoint, args: &args }.render(tmpl, context! { bill, items }),
        None => Ok(to_bills_index(&sess, "Hóa đơn không tồn tại.")),
    }
}

pub async fn detail(State(st): State<AppState>, Extension(sess): Extension<Session>, Path(id): Path<i64>, Query(args): Args) -> HResult {
    show(st, sess, id, args, "bills.detail", "view_bill.html").await
}

pub async fn print_bill(State(st): State<AppState>, Extension(sess): Extension<Session>, Path(id): Path<i64>, Query(args): Args) -> HResult {
    show(st, sess, id, args, "bills.print_bill", "print_bill.html").await
}

pub async fn update_discount(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    Path(id): Path<i64>,
    Form(form): FormData,
) -> HResult {
    if let Err(r) = sess.check_csrf_form(&form) {
        return Ok(r);
    }
    let detail_url = url("bills.detail", &[("bill_id", &id.to_string())]);
    let Some(discount_percent) = parse_number(form.get("discount_percent").map(String::as_str).unwrap_or("")) else {
        sess.flash("error", "Chiết khấu không hợp lệ.");
        return Ok(redirect(&detail_url));
    };
    let discount_percent = discount_percent.clamp(0.0, 100.0);

    let conn = st.db();
    if query_one(&conn, "SELECT id FROM bills WHERE id=?", [id])?.is_none() {
        return Ok(to_bills_index(&sess, "Hóa đơn không tồn tại."));
    }
    let subtotal_amount: f64 =
        conn.query_row("SELECT COALESCE(SUM(subtotal), 0) FROM bill_items WHERE bill_id=?", [id], |r| r.get(0))?;
    let discount_amount = subtotal_amount * discount_percent / 100.0;
    let total_amount = (subtotal_amount - discount_amount).max(0.0);
    conn.execute(
        "UPDATE bills SET subtotal_amount=?, discount_percent=?, discount_amount=?, total_amount=? WHERE id=?",
        params![subtotal_amount, discount_percent, discount_amount, total_amount, id],
    )?;
    sess.flash("success", "Đã cập nhật chiết khấu.");
    Ok(redirect(&detail_url))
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
    let deleted = {
        // Hoàn kho (đúng số đã trừ) + xóa trong một giao dịch
        let mut conn = st.db();
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE products SET stock = COALESCE(stock, 0) + COALESCE(
                (SELECT SUM(COALESCE(stock_deducted, quantity)) FROM bill_items WHERE bill_id=?1 AND product_id=products.id), 0)
             WHERE id IN (SELECT product_id FROM bill_items WHERE bill_id=?1)",
            [id],
        )?;
        let n = tx.execute("DELETE FROM bills WHERE id=?", [id])?;
        tx.commit()?;
        n
    };
    if deleted == 0 {
        return Ok(to_bills_index(&sess, "Hóa đơn không tồn tại (có thể đã bị xóa trước đó)."));
    }
    sess.flash("success", "Đã xóa hóa đơn.");
    Ok(redirect(&url("bills.index", &[])))
}

// ---------------------------------------------------------------- Theo khách hàng

/// Chọn hóa đơn theo `ids=1,2,3` hoặc `phone=...`. Lỗi -> thông báo flash.
fn select_customer_bills(conn: &Connection, args: &HashMap<String, String>) -> Result<(Vec<Row>, String), String> {
    let ids_str = arg(args, "ids");
    let phone = arg(args, "phone");
    if !ids_str.is_empty() {
        let mut ids = Vec::new();
        for part in ids_str.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            ids.push(part.parse::<i64>().map_err(|_| "Mã hóa đơn không hợp lệ.".to_string())?);
        }
        if ids.is_empty() {
            return Err("Vui lòng chọn ít nhất một hóa đơn.".into());
        }
        let placeholders = vec!["?"; ids.len()].join(",");
        let bills = query(
            conn,
            &format!("SELECT * FROM bills WHERE id IN ({placeholders}) ORDER BY sale_date DESC, id DESC"),
            params_from_iter(ids),
        )
        .map_err(|e| e.to_string())?;
        if bills.is_empty() {
            return Err("Không tìm thấy hóa đơn nào được chọn.".into());
        }
        let phones: BTreeSet<&str> = bills.iter().map(|b| b.str("buyer_phone")).filter(|p| !p.is_empty()).collect();
        let phone = if phones.is_empty() { "N/A".to_string() } else { phones.into_iter().collect::<Vec<_>>().join(", ") };
        Ok((bills, phone))
    } else {
        if phone.is_empty() {
            return Err("Vui lòng nhập số điện thoại khách hàng.".into());
        }
        let bills = query(
            conn,
            "SELECT * FROM bills WHERE TRIM(buyer_phone)=? ORDER BY sale_date DESC, id DESC",
            [&phone],
        )
        .map_err(|e| e.to_string())?;
        if bills.is_empty() {
            return Err("Không tìm thấy hóa đơn cho số điện thoại này.".into());
        }
        Ok((bills, phone))
    }
}

fn join_unique(bills: &[Row], key: &str) -> String {
    let set: BTreeSet<&str> = bills.iter().map(|b| b.str(key)).filter(|s| !s.is_empty()).collect();
    set.into_iter().collect::<Vec<_>>().join(", ")
}

pub async fn customer_summary(State(st): State<AppState>, Extension(sess): Extension<Session>, Query(args): Args) -> HResult {
    let selected = select_customer_bills(&st.db(), &args);
    let (bills, phone) = match selected {
        Ok(v) => v,
        Err(msg) => return Ok(to_bills_index(&sess, &msg)),
    };
    let subtotal: f64 = bills
        .iter()
        .map(|b| if b.f64("subtotal_amount") != 0.0 { b.f64("subtotal_amount") } else { b.f64("total_amount") })
        .sum();
    let summary = json!({
        "phone": phone,
        "buyer_names": join_unique(&bills, "buyer_name"),
        "buyer_addresses": join_unique(&bills, "buyer_address"),
        "invoice_count": bills.len(),
        "subtotal_amount": subtotal,
        "discount_amount": bills.iter().map(|b| b.f64("discount_amount")).sum::<f64>(),
        "total_amount": bills.iter().map(|b| b.f64("total_amount")).sum::<f64>(),
        "last_purchase": bills.first().map(|b| b.str("sale_date")).unwrap_or(""),
    });
    Page { state: &st, session: &sess, endpoint: "bills.customer_summary", args: &args }
        .render("customer_summary.html", context! { summary, bills })
}

pub async fn print_customer_invoices(State(st): State<AppState>, Extension(sess): Extension<Session>, Query(args): Args) -> HResult {
    let groups = {
        let conn = st.db();
        match select_customer_bills(&conn, &args) {
            Ok((bills, phone)) => {
                let mut groups = Vec::with_capacity(bills.len());
                for bill in bills {
                    let items = query(&conn, "SELECT * FROM bill_items WHERE bill_id=? ORDER BY id", [bill.i64("id")])?;
                    groups.push(json!({ "bill": bill, "items": items }));
                }
                Ok((groups, phone))
            }
            Err(msg) => Err(msg),
        }
    };
    match groups {
        Ok((invoice_groups, phone)) => Page { state: &st, session: &sess, endpoint: "bills.print_customer_invoices", args: &args }
            .render("print_customer_invoices.html", context! { phone, invoice_groups }),
        Err(msg) => Ok(to_bills_index(&sess, &msg)),
    }
}

// ---------------------------------------------------------------- Xuất Excel

pub async fn export_excel(State(st): State<AppState>, Query(args): Args) -> HResult {
    let conn = st.db();
    Ok(export::bills_excel(&conn, &arg(&args, "date_from"), &arg(&args, "date_to"))?)
}

pub async fn export_detail_excel(State(st): State<AppState>, Extension(sess): Extension<Session>, Path(id): Path<i64>) -> HResult {
    let conn = st.db();
    match load_bill(&conn, id)? {
        Some((bill, items)) => Ok(export::bill_detail_excel(&bill, &items)?),
        None => Ok(to_bills_index(&sess, "Hóa đơn không tồn tại.")),
    }
}

// ---------------------------------------------------------------- Tùy chọn in

const PRINT_OPTIONS_KEY: &str = "print_options";
const MAX_PRINT_IMAGE_LENGTH: usize = 2_000_000;
const PRINT_CHOICES: &[(&str, &[&str])] = &[
    ("fontSize", &["normal", "small", "large", "xlarge", "xxlarge"]),
    ("margin", &["normal", "tight", "wide"]),
    ("rowHeight", &["normal", "compact", "roomy"]),
    ("imagePosition", &["none", "header", "payment", "footer"]),
    ("imageSize", &["medium", "small", "large"]),
];
const PRINT_TOGGLES: &[&str] = &["hidePayment", "hideSignatures", "hideFooter"];

fn print_defaults() -> Map<String, J> {
    match json!({
        "fontSize": "normal", "margin": "normal", "rowHeight": "normal",
        "imagePosition": "none", "imageSize": "medium", "imageData": "",
        "hidePayment": false, "hideSignatures": false, "hideFooter": false,
        "textData": {}, "colWidths": {},
    }) {
        J::Object(m) => m,
        _ => unreachable!(),
    }
}

fn read_print_options(conn: &Connection) -> rusqlite::Result<Map<String, J>> {
    let mut opts = print_defaults();
    let raw: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key=?", [PRINT_OPTIONS_KEY], |r| r.get(0))
        .ok();
    if let Some(J::Object(stored)) = raw.and_then(|s| serde_json::from_str::<J>(&s).ok()) {
        opts.extend(stored);
    }
    Ok(opts)
}

fn truthy(v: &J) -> bool {
    match v {
        J::Null => false,
        J::Bool(b) => *b,
        J::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        J::String(s) => !s.is_empty(),
        J::Array(a) => !a.is_empty(),
        J::Object(o) => !o.is_empty(),
    }
}

fn normalize_print_options(data: &Map<String, J>, current: &Map<String, J>) -> Result<Map<String, J>, String> {
    let defaults = print_defaults();
    let mut out = defaults.clone();
    for (key, choices) in PRINT_CHOICES {
        let mut value = j_str(data.get(*key));
        if value.is_empty() {
            value = j_str(current.get(*key));
        }
        let value = if choices.contains(&value.as_str()) { value } else { j_str(defaults.get(*key)) };
        out.insert(key.to_string(), J::String(value));
    }
    for key in PRINT_TOGGLES {
        let v = data.get(*key).or_else(|| current.get(*key)).map(truthy).unwrap_or(false);
        out.insert(key.to_string(), J::Bool(v));
    }
    let image = data.get("imageData").or_else(|| current.get("imageData"));
    let mut image = image.and_then(J::as_str).unwrap_or("").to_string();
    if !image.is_empty() && !image.starts_with("data:image/") {
        image.clear();
    }
    if image.len() > MAX_PRINT_IMAGE_LENGTH {
        return Err("Ảnh QR quá lớn. Vui lòng chọn ảnh nhỏ hơn 1.5MB.".into());
    }
    out.insert("imageData".into(), J::String(image));

    let text = data.get("textData").or_else(|| current.get("textData"));
    let mut text_out = Map::new();
    if let Some(J::Object(obj)) = text {
        for (k, v) in obj {
            if !v.is_null() {
                text_out.insert(k.clone(), J::String(j_str(Some(v))));
            }
        }
    }
    out.insert("textData".into(), J::Object(text_out));

    // Độ rộng cột bảng (kéo như Excel): { "bill": [8.5, 40, ...], ... } — đơn vị % bề rộng bảng
    let cols = data.get("colWidths").or_else(|| current.get("colWidths"));
    let mut cols_out = Map::new();
    if let Some(J::Object(obj)) = cols {
        for (kind, widths) in obj.iter().take(8) {
            let valid_kind = !kind.is_empty() && kind.len() <= 20 && kind.chars().all(|c| c.is_ascii_alphanumeric());
            let Some(arr) = widths.as_array().filter(|a| valid_kind && (1..=16).contains(&a.len())) else { continue };
            let nums: Option<Vec<J>> = arr
                .iter()
                .map(|v| v.as_f64().filter(|f| f.is_finite()).map(|f| json!((f.clamp(1.0, 100.0) * 100.0).round() / 100.0)))
                .collect();
            if let Some(nums) = nums {
                cols_out.insert(kind.clone(), J::Array(nums));
            }
        }
    }
    out.insert("colWidths".into(), J::Object(cols_out));
    Ok(out)
}

pub async fn get_print_options(State(st): State<AppState>) -> HResult {
    let opts = read_print_options(&st.db())?;
    Ok(Json(J::Object(opts)).into_response())
}

pub async fn save_print_options(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    headers: HeaderMap,
    body: Bytes,
) -> HResult {
    if let Err(r) = sess.check_csrf_header(&headers) {
        return Ok(r);
    }
    let data = serde_json::from_slice::<J>(&body).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let conn = st.db();
    let current = read_print_options(&conn)?;
    let options = match normalize_print_options(&data, &current) {
        Ok(o) => o,
        Err(msg) => return Ok(json_error(&msg)),
    };
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![PRINT_OPTIONS_KEY, serde_json::to_string(&options)?],
    )?;
    Ok(Json(json!({ "success": true, "options": options })).into_response())
}
