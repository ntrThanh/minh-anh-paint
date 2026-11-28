//! SQLite: giữ nguyên schema của bản Python cũ để mở thẳng file minhanh.db do bản đó tạo ra.

use std::path::Path;

use anyhow::{bail, Context};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, DatabaseName, OpenFlags, OptionalExtension, Params};
use serde_json::{Map, Value as J};

/// Tăng số này mỗi khi thêm bảng/cột mới (chỉ THÊM, không xóa/đổi tên).
/// App cũ gặp DB có user_version lớn hơn sẽ từ chối mở để tránh ghi sai.
pub const SCHEMA_VERSION: i64 = 2;

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS admins (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT UNIQUE NOT NULL,
    full_name TEXT NOT NULL,
    phone TEXT,
    username TEXT UNIQUE NOT NULL,
    password TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'admin',
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT UNIQUE NOT NULL,
    name TEXT NOT NULL,
    category TEXT,
    unit TEXT DEFAULT '',
    unit_price REAL NOT NULL DEFAULT 0,
    stock INTEGER DEFAULT 0,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS bills (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT UNIQUE NOT NULL,
    buyer_name TEXT NOT NULL,
    buyer_phone TEXT,
    buyer_address TEXT DEFAULT '',
    subtotal_amount REAL NOT NULL DEFAULT 0,
    discount_percent REAL NOT NULL DEFAULT 0,
    discount_amount REAL NOT NULL DEFAULT 0,
    total_amount REAL NOT NULL DEFAULT 0,
    seller_name TEXT NOT NULL,
    sale_date DATETIME DEFAULT CURRENT_TIMESTAMP,
    created_by INTEGER,
    FOREIGN KEY (created_by) REFERENCES admins(id)
);

CREATE TABLE IF NOT EXISTS bill_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bill_id INTEGER NOT NULL,
    product_id INTEGER NOT NULL,
    product_code TEXT,
    product_name TEXT,
    product_unit TEXT DEFAULT '',
    quantity INTEGER NOT NULL DEFAULT 1,
    unit_price REAL NOT NULL DEFAULT 0,
    subtotal REAL NOT NULL DEFAULT 0,
    FOREIGN KEY (bill_id) REFERENCES bills(id) ON DELETE CASCADE,
    FOREIGN KEY (product_id) REFERENCES products(id)
);

CREATE TABLE IF NOT EXISTS backup_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    filename TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    file_size INTEGER DEFAULT 0,
    is_manual INTEGER DEFAULT 0
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT
);
"#;

/// Index tạo sau khi đã bổ sung cột (DB rất cũ có thể thiếu cột).
const INDEX_SQL: &str = r#"
CREATE INDEX IF NOT EXISTS idx_bills_sale_date ON bills(sale_date);
CREATE INDEX IF NOT EXISTS idx_bills_buyer_phone ON bills(buyer_phone);
CREATE INDEX IF NOT EXISTS idx_bill_items_bill_id ON bill_items(bill_id);
CREATE INDEX IF NOT EXISTS idx_bill_items_product_id ON bill_items(product_id);
"#;

/// (bảng, cột, kiểu) — các cột bản Python thêm dần theo thời gian.
const ADDED_COLUMNS: &[(&str, &str, &str)] = &[
    ("bills", "subtotal_amount", "REAL NOT NULL DEFAULT 0"),
    ("bills", "discount_percent", "REAL NOT NULL DEFAULT 0"),
    ("bills", "discount_amount", "REAL NOT NULL DEFAULT 0"),
    ("bills", "buyer_address", "TEXT DEFAULT ''"),
    ("products", "unit", "TEXT DEFAULT ''"),
    ("bill_items", "product_unit", "TEXT DEFAULT ''"),
    // v2: số lượng THỰC SỰ đã trừ kho (kho không đủ thì trừ ít hơn số bán).
    // NULL = dòng cũ trước v2 -> coi như đã trừ đúng bằng số lượng.
    ("bill_items", "stock_deducted", "INTEGER"),
];

pub fn open(path: &Path) -> anyhow::Result<Connection> {
    let conn = Connection::open(path)
        .with_context(|| format!("Không mở được cơ sở dữ liệu {}", path.display()))?;
    conn.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn user_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

pub fn migrate(conn: &Connection) -> anyhow::Result<()> {
    let version = user_version(conn)?;
    if version > SCHEMA_VERSION {
        bail!(
            "Dữ liệu được tạo bởi phiên bản app mới hơn (schema {version} > {SCHEMA_VERSION}). \
             Hãy cập nhật app lên bản mới nhất."
        );
    }
    conn.execute_batch(SCHEMA_SQL)?;
    for (table, column, decl) in ADDED_COLUMNS {
        if !has_column(conn, table, column)? {
            conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"))?;
        }
    }
    conn.execute_batch(INDEX_SQL)?;
    conn.execute("INSERT OR IGNORE INTO settings (key, value) VALUES ('last_backup', '')", [])?;
    conn.execute("INSERT OR IGNORE INTO settings (key, value) VALUES ('print_options', '{}')", [])?;
    conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |r| r.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn integrity_ok(conn: &Connection) -> rusqlite::Result<bool> {
    let result: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    Ok(result == "ok")
}

/// Sao lưu nguyên vẹn (an toàn khi đang ở chế độ WAL).
pub fn backup_to(conn: &Connection, dest: &Path) -> anyhow::Result<()> {
    conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE)")?;
    conn.backup(DatabaseName::Main, dest, None)
        .with_context(|| format!("Không sao lưu được vào {}", dest.display()))?;
    Ok(())
}

/// Kiểm tra một file .db bên ngoài trước khi nhập/khôi phục.
pub fn validate_external(path: &Path) -> anyhow::Result<()> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .context("File không phải cơ sở dữ liệu SQLite hợp lệ")?;
    if !integrity_ok(&conn).context("File không phải cơ sở dữ liệu SQLite hợp lệ")? {
        bail!("File dữ liệu bị hỏng (integrity_check thất bại)");
    }
    for table in ["products", "bills", "bill_items"] {
        let exists: Option<String> = conn
            .query_row(
                "SELECT name FROM sqlite_master WHERE type='table' AND name=?",
                [table],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            bail!("File không phải dữ liệu Sơn Minh Anh (thiếu bảng {table})");
        }
    }
    if user_version(&conn)? > SCHEMA_VERSION {
        bail!("File dữ liệu thuộc phiên bản app mới hơn, hãy cập nhật app trước");
    }
    Ok(())
}

/// Ghi đè DB đang mở bằng nội dung file `src` (đã validate), rồi nâng cấp schema.
pub fn restore_from(conn: &mut Connection, src: &Path) -> anyhow::Result<()> {
    conn.restore(DatabaseName::Main, src, None::<fn(rusqlite::backup::Progress)>)
        .context("Khôi phục dữ liệu thất bại")?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    migrate(conn)?;
    Ok(())
}

// ---------- Truy vấn trả về JSON để đưa thẳng vào template ----------

pub type Row = Map<String, J>;

fn to_json(v: ValueRef<'_>) -> J {
    match v {
        ValueRef::Null => J::Null,
        ValueRef::Integer(i) => J::from(i),
        ValueRef::Real(f) => serde_json::Number::from_f64(f).map(J::Number).unwrap_or(J::Null),
        ValueRef::Text(t) => J::String(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(_) => J::Null,
    }
}

pub fn query<P: Params>(conn: &Connection, sql: &str, params: P) -> rusqlite::Result<Vec<Row>> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let rows = stmt.query_map(params, |r| {
        let mut m = Map::with_capacity(names.len());
        for (i, name) in names.iter().enumerate() {
            m.insert(name.clone(), to_json(r.get_ref(i)?));
        }
        Ok(m)
    })?;
    rows.collect()
}

pub fn query_one<P: Params>(conn: &Connection, sql: &str, params: P) -> rusqlite::Result<Option<Row>> {
    Ok(query(conn, sql, params)?.into_iter().next())
}

/// Đọc nhanh giá trị từ Row.
pub trait RowExt {
    fn f64(&self, key: &str) -> f64;
    fn i64(&self, key: &str) -> i64;
    fn str(&self, key: &str) -> &str;
}

impl RowExt for Row {
    fn f64(&self, key: &str) -> f64 {
        match self.get(key) {
            Some(J::Number(n)) => n.as_f64().unwrap_or(0.0),
            Some(J::String(s)) => s.trim().parse().unwrap_or(0.0),
            _ => 0.0,
        }
    }
    fn i64(&self, key: &str) -> i64 {
        match self.get(key) {
            Some(J::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
            Some(J::String(s)) => s.trim().parse().unwrap_or(0),
            _ => 0,
        }
    }
    fn str(&self, key: &str) -> &str {
        match self.get(key) {
            Some(J::String(s)) => s,
            _ => "",
        }
    }
}
