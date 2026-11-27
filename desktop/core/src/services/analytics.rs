use std::collections::HashMap;

use rusqlite::Connection;
use serde_json::{json, Value as J};

use crate::db::{query, query_one, Row, RowExt};
use crate::util::now_local;

pub struct Dashboard {
    pub stats: J,
    pub recent_bills: Vec<Row>,
    pub top_products: Vec<Row>,
    pub daily_revenue: Vec<J>,
}

fn scalar_f64(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> rusqlite::Result<f64> {
    conn.query_row(sql, p, |r| r.get::<_, Option<f64>>(0)).map(|v| v.unwrap_or(0.0))
}

fn scalar_i64(conn: &Connection, sql: &str) -> rusqlite::Result<i64> {
    conn.query_row(sql, [], |r| r.get(0))
}

pub fn dashboard_stats(conn: &Connection) -> rusqlite::Result<Dashboard> {
    let now = now_local();
    let today = now.format("%Y-%m-%d").to_string();
    let month = now.format("%Y-%m").to_string();

    let stats = json!({
        "total_products": scalar_i64(conn, "SELECT COUNT(*) FROM products")?,
        "total_bills": scalar_i64(conn, "SELECT COUNT(*) FROM bills")?,
        "revenue_today": scalar_f64(conn, "SELECT COALESCE(SUM(total_amount),0) FROM bills WHERE DATE(sale_date)=?", [&today])?,
        "revenue_month": scalar_f64(conn, "SELECT COALESCE(SUM(total_amount),0) FROM bills WHERE strftime('%Y-%m', sale_date)=?", [&month])?,
        "low_stock_count": scalar_i64(conn, "SELECT COUNT(*) FROM products WHERE stock <= 10")?,
    });

    let recent_bills = query(
        conn,
        "SELECT id, code, buyer_name, total_amount, sale_date, seller_name FROM bills ORDER BY id DESC LIMIT 6",
        [],
    )?;
    let top_products = query(
        conn,
        "SELECT p.name, SUM(bi.quantity) AS total_qty, SUM(bi.subtotal) AS total_rev
         FROM bill_items bi JOIN products p ON p.id = bi.product_id
         GROUP BY bi.product_id ORDER BY total_qty DESC LIMIT 5",
        [],
    )?;

    // 7 ngày gần nhất bằng 1 truy vấn
    let days: Vec<_> = (0..7).rev().map(|i| now - chrono::Duration::days(i)).collect();
    let rows = query(
        conn,
        "SELECT DATE(sale_date) AS day, COALESCE(SUM(total_amount),0) AS s FROM bills WHERE sale_date >= ? GROUP BY day",
        [days[0].format("%Y-%m-%d").to_string()],
    )?;
    let by_day: HashMap<String, f64> = rows.iter().map(|r| (r.str("day").to_string(), r.f64("s"))).collect();
    let daily_revenue = days
        .iter()
        .map(|d| {
            let key = d.format("%Y-%m-%d").to_string();
            json!({ "label": d.format("%d/%m").to_string(), "amount": by_day.get(&key).copied().unwrap_or(0.0) })
        })
        .collect();

    Ok(Dashboard { stats, recent_bills, top_products, daily_revenue })
}

pub struct Range {
    pub daily: Vec<Row>,
    pub top_products: Vec<Row>,
    pub summary: Option<Row>,
}

pub fn range(conn: &Connection, date_from: &str, date_to: &str) -> rusqlite::Result<Range> {
    let daily = query(
        conn,
        "SELECT DATE(sale_date) AS day, COUNT(*) AS count, SUM(total_amount) AS revenue
         FROM bills WHERE DATE(sale_date) BETWEEN ?1 AND ?2 GROUP BY day ORDER BY day",
        [date_from, date_to],
    )?;
    let top_products = query(
        conn,
        "SELECT bi.product_name, SUM(bi.quantity) AS qty, SUM(bi.subtotal) AS revenue
         FROM bill_items bi JOIN bills b ON b.id = bi.bill_id
         WHERE DATE(b.sale_date) BETWEEN ?1 AND ?2
         GROUP BY bi.product_id ORDER BY qty DESC LIMIT 10",
        [date_from, date_to],
    )?;
    let summary = query_one(
        conn,
        "SELECT COALESCE(SUM(total_amount),0) AS total_revenue, COUNT(*) AS total_bills
         FROM bills WHERE DATE(sale_date) BETWEEN ?1 AND ?2",
        [date_from, date_to],
    )?;
    Ok(Range { daily, top_products, summary })
}
