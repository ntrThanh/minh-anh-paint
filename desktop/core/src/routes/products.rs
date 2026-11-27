use std::collections::HashMap;

use axum::extract::{Form, Path, Query, State};
use axum::response::{IntoResponse, Json};
use axum::Extension;
use minijinja::context;
use rusqlite::params;

use crate::db::{query, query_one, Row};
use crate::error::HResult;
use crate::render::{redirect, url, Page};
use crate::services::export;
use crate::session::Session;
use crate::state::AppState;
use crate::util::{next_code, parse_number, sanitize};

type Args = Query<HashMap<String, String>>;
type FormData = Form<HashMap<String, String>>;

pub async fn index(State(st): State<AppState>, Extension(sess): Extension<Session>, Query(args): Args) -> HResult {
    let search = sanitize(args.get("q").map(String::as_str));
    let products = {
        let conn = st.db();
        if search.is_empty() {
            query(&conn, "SELECT * FROM products ORDER BY id DESC", [])?
        } else {
            let like = format!("%{search}%");
            query(&conn, "SELECT * FROM products WHERE code LIKE ?1 OR name LIKE ?1 ORDER BY id DESC", [like])?
        }
    };
    Page { state: &st, session: &sess, endpoint: "products.index", args: &args }
        .render("products.html", context! { products, search })
}

fn render_form(st: &AppState, sess: &Session, endpoint: &'static str, product: Option<Row>) -> HResult {
    let args = HashMap::new();
    Page { state: st, session: sess, endpoint, args: &args }.render("product_form.html", context! { product })
}

/// Đọc dữ liệu form sản phẩm. Lỗi -> thông báo tiếng Việt.
struct ProductInput {
    name: String,
    category: String,
    unit: String,
    unit_price: f64,
    stock: i64,
}

/// `default_stock`: giá trị khi ô tồn kho để trống (thêm mới: 10, sửa: giữ tồn kho hiện tại).
fn read_form(form: &HashMap<String, String>, default_stock: i64) -> Result<ProductInput, &'static str> {
    let unit_price = parse_number(form.get("unit_price").map(String::as_str).unwrap_or("0"))
        .ok_or("Đơn giá hoặc tồn kho không hợp lệ.")?;
    let stock = match form.get("stock").map(|s| s.trim()) {
        None | Some("") => default_stock,
        Some(s) => s.parse::<i64>().map_err(|_| "Đơn giá hoặc tồn kho không hợp lệ.")?,
    };
    Ok(ProductInput {
        name: sanitize(form.get("name").map(String::as_str)),
        category: sanitize(form.get("category").map(String::as_str)),
        unit: sanitize(form.get("unit").map(String::as_str)),
        unit_price,
        stock,
    })
}

pub async fn add_form(State(st): State<AppState>, Extension(sess): Extension<Session>) -> HResult {
    render_form(&st, &sess, "products.add", None)
}

pub async fn add(State(st): State<AppState>, Extension(sess): Extension<Session>, Form(form): FormData) -> HResult {
    if let Err(r) = sess.check_csrf_form(&form) {
        return Ok(r);
    }
    let input = match read_form(&form, 10) {
        Ok(i) => i,
        Err(msg) => {
            sess.flash("error", msg);
            return render_form(&st, &sess, "products.add", None);
        }
    };
    if input.name.is_empty() {
        sess.flash("error", "Tên sản phẩm không được để trống.");
        return render_form(&st, &sess, "products.add", None);
    }
    let code = {
        let conn = st.db();
        let code = next_code(&conn, "SP", "products", "code")?;
        conn.execute(
            "INSERT INTO products (code, name, category, unit, unit_price, stock) VALUES (?, ?, ?, ?, ?, ?)",
            params![code, input.name, input.category, input.unit, input.unit_price, input.stock],
        )?;
        code
    };
    sess.flash("success", format!("Đã thêm sản phẩm {code}."));
    Ok(redirect(&url("products.index", &[])))
}

fn load(st: &AppState, id: i64) -> rusqlite::Result<Option<Row>> {
    query_one(&st.db(), "SELECT * FROM products WHERE id=?", [id])
}

pub async fn edit_form(State(st): State<AppState>, Extension(sess): Extension<Session>, Path(id): Path<i64>) -> HResult {
    match load(&st, id)? {
        Some(p) => render_form(&st, &sess, "products.edit", Some(p)),
        None => {
            sess.flash("error", "Sản phẩm không tồn tại.");
            Ok(redirect(&url("products.index", &[])))
        }
    }
}

pub async fn edit(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    Path(id): Path<i64>,
    Form(form): FormData,
) -> HResult {
    let Some(product) = load(&st, id)? else {
        sess.flash("error", "Sản phẩm không tồn tại.");
        return Ok(redirect(&url("products.index", &[])));
    };
    if let Err(r) = sess.check_csrf_form(&form) {
        return Ok(r);
    }
    let current_stock = crate::db::RowExt::i64(&product, "stock");
    let input = match read_form(&form, current_stock) {
        Ok(i) => i,
        Err(msg) => {
            sess.flash("error", msg);
            return render_form(&st, &sess, "products.edit", Some(product));
        }
    };
    if input.name.is_empty() {
        sess.flash("error", "Tên sản phẩm không được để trống.");
        return render_form(&st, &sess, "products.edit", Some(product));
    }
    st.db().execute(
        "UPDATE products SET name=?, category=?, unit=?, unit_price=?, stock=? WHERE id=?",
        params![input.name, input.category, input.unit, input.unit_price, input.stock, id],
    )?;
    sess.flash("success", "Đã cập nhật sản phẩm.");
    Ok(redirect(&url("products.index", &[])))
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
    let result = st.db().execute("DELETE FROM products WHERE id=?", [id]);
    match result {
        Ok(0) => sess.flash("error", "Sản phẩm không tồn tại (có thể đã bị xóa trước đó)."),
        Ok(_) => sess.flash("success", "Đã xóa sản phẩm."),
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => {
            sess.flash("error", "Không thể xóa sản phẩm đã có trong hóa đơn.")
        }
        Err(e) => return Err(e.into()),
    }
    Ok(redirect(&url("products.index", &[])))
}

pub async fn search_api(State(st): State<AppState>, Query(args): Args) -> HResult {
    let q = sanitize(args.get("q").map(String::as_str));
    let rows = query(
        &st.db(),
        "SELECT id, code, name, unit, unit_price, stock FROM products WHERE code LIKE ?1 OR name LIKE ?1 ORDER BY name LIMIT 25",
        [format!("%{q}%")],
    )?;
    Ok(Json(rows).into_response())
}

pub async fn export_excel(State(st): State<AppState>) -> HResult {
    let conn = st.db();
    Ok(export::products_excel(&conn)?)
}
