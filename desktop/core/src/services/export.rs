//! Xuất Excel (thay openpyxl). Giữ nguyên tên sheet / cột như bản Python.

use axum::response::Response;
use rusqlite::{params_from_iter, Connection};
use rust_xlsxwriter::{Color, Format, FormatAlign, Workbook, Worksheet, XlsxError};

use crate::db::{query, Row, RowExt};
use crate::render::{attachment, XLSX_MIME};
use crate::util::now_local;

pub enum Cell {
    S(String),
    N(f64),
    Empty,
}

impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Cell::S(s.to_string())
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        Cell::S(s)
    }
}
impl From<f64> for Cell {
    fn from(n: f64) -> Self {
        Cell::N(n)
    }
}
impl From<i64> for Cell {
    fn from(n: i64) -> Self {
        Cell::N(n as f64)
    }
}

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1E3A5F))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
}

/// Ghi từng dòng và tự tính độ rộng cột (giống auto_width bản Python).
pub struct Sheet<'a> {
    ws: &'a mut Worksheet,
    row: u32,
    widths: Vec<usize>,
}

impl<'a> Sheet<'a> {
    pub fn new(ws: &'a mut Worksheet, name: &str) -> Result<Self, XlsxError> {
        ws.set_name(name)?;
        Ok(Sheet { ws, row: 0, widths: Vec::new() })
    }

    fn track(&mut self, col: usize, len: usize) {
        if self.widths.len() <= col {
            self.widths.resize(col + 1, 0);
        }
        self.widths[col] = self.widths[col].max(len);
    }

    pub fn header(&mut self, cols: &[&str]) -> Result<(), XlsxError> {
        let fmt = header_format();
        for (i, c) in cols.iter().enumerate() {
            self.ws.write_string_with_format(self.row, i as u16, *c, &fmt)?;
            self.track(i, c.chars().count());
        }
        self.row += 1;
        Ok(())
    }

    pub fn row(&mut self, cells: Vec<Cell>) -> Result<(), XlsxError> {
        for (i, cell) in cells.into_iter().enumerate() {
            match cell {
                Cell::S(s) => {
                    if !s.is_empty() {
                        self.ws.write_string(self.row, i as u16, &s)?;
                    }
                    self.track(i, s.chars().count());
                }
                Cell::N(n) => {
                    self.ws.write_number(self.row, i as u16, n)?;
                    self.track(i, n.to_string().len());
                }
                Cell::Empty => {}
            }
        }
        self.row += 1;
        Ok(())
    }

    pub fn title(&mut self, text: &str, fmt: &Format) -> Result<(), XlsxError> {
        self.ws.write_string_with_format(self.row, 0, text, fmt)?;
        self.track(0, text.chars().count());
        self.row += 1;
        Ok(())
    }

    pub fn finish(self) -> Result<(), XlsxError> {
        for (i, w) in self.widths.iter().enumerate() {
            self.ws.set_column_width(i as u16, ((*w + 4).min(42)) as f64)?;
        }
        Ok(())
    }
}

fn prefix(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `a or b` của Python cho số tiền.
fn or_f64(row: &Row, a: &str, b: &str) -> f64 {
    let v = row.f64(a);
    if v != 0.0 { v } else { row.f64(b) }
}

fn fmt_percent(p: f64) -> String {
    if p.fract() == 0.0 { format!("{}", p as i64) } else { format!("{p}") }
}

fn stamp() -> String {
    now_local().format("%Y%m%d_%H%M").to_string()
}

pub fn products_excel(conn: &Connection) -> anyhow::Result<Response> {
    let mut wb = Workbook::new();
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Sản phẩm")?;
        s.header(&["Mã SP", "Tên sản phẩm", "Loại", "ĐVT", "Đơn giá", "Tồn kho", "Ngày tạo"])?;
        for r in query(conn, "SELECT code, name, category, unit, unit_price, stock, created_at FROM products ORDER BY id DESC", [])? {
            s.row(vec![
                r.str("code").into(),
                r.str("name").into(),
                r.str("category").into(),
                r.str("unit").into(),
                r.f64("unit_price").into(),
                r.i64("stock").into(),
                prefix(r.str("created_at"), 10).into(),
            ])?;
        }
        s.finish()?;
    }
    Ok(attachment(wb.save_to_buffer()?, &format!("san_pham_{}.xlsx", stamp()), XLSX_MIME))
}

pub fn bills_excel(conn: &Connection, date_from: &str, date_to: &str) -> anyhow::Result<Response> {
    let mut sql = String::from("SELECT * FROM bills WHERE 1=1");
    let mut args = Vec::new();
    if !date_from.is_empty() {
        sql.push_str(" AND DATE(sale_date) >= ?");
        args.push(date_from.to_string());
    }
    if !date_to.is_empty() {
        sql.push_str(" AND DATE(sale_date) <= ?");
        args.push(date_to.to_string());
    }
    sql.push_str(" ORDER BY id DESC");
    let bills = query(conn, &sql, params_from_iter(args))?;

    let mut wb = Workbook::new();
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Hóa đơn")?;
        s.header(&["Mã hóa đơn", "Người mua", "SĐT", "Địa chỉ", "Tạm tính", "Chiết khấu %", "Tiền chiết khấu", "Tổng tiền", "Người bán", "Ngày mua"])?;
        for b in &bills {
            s.row(vec![
                b.str("code").into(),
                b.str("buyer_name").into(),
                b.str("buyer_phone").into(),
                b.str("buyer_address").into(),
                or_f64(b, "subtotal_amount", "total_amount").into(),
                b.f64("discount_percent").into(),
                b.f64("discount_amount").into(),
                b.f64("total_amount").into(),
                b.str("seller_name").into(),
                prefix(b.str("sale_date"), 10).into(),
            ])?;
        }
        s.finish()?;
    }
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Chi tiết hóa đơn")?;
        s.header(&["Mã hóa đơn", "Mã SP", "Tên SP", "ĐVT", "Số lượng", "Đơn giá", "Thành tiền"])?;
        for b in &bills {
            for it in query(conn, "SELECT * FROM bill_items WHERE bill_id=? ORDER BY id", [b.i64("id")])? {
                s.row(vec![
                    b.str("code").into(),
                    it.str("product_code").into(),
                    it.str("product_name").into(),
                    it.str("product_unit").into(),
                    it.i64("quantity").into(),
                    it.f64("unit_price").into(),
                    it.f64("subtotal").into(),
                ])?;
            }
        }
        s.finish()?;
    }
    Ok(attachment(wb.save_to_buffer()?, &format!("hoa_don_{}.xlsx", stamp()), XLSX_MIME))
}

pub fn bill_detail_excel(bill: &Row, items: &[Row]) -> anyhow::Result<Response> {
    let mut wb = Workbook::new();
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Hóa đơn")?;
        let title = Format::new().set_bold().set_font_size(16).set_font_color(Color::RGB(0x1E3A5F));
        s.title("CỬA HÀNG SƠN MINH ANH", &title)?;
        let plain = Format::new();
        s.title(&format!("Mã hóa đơn: {}", bill.str("code")), &plain)?;
        s.title(&format!("Ngày mua: {}", prefix(bill.str("sale_date"), 16)), &plain)?;
        s.title(&format!("Người mua: {}", bill.str("buyer_name")), &plain)?;
        s.title(&format!("SĐT: {}", bill.str("buyer_phone")), &plain)?;
        s.title(&format!("Địa chỉ: {}", bill.str("buyer_address")), &plain)?;
        s.title(&format!("Người bán: {}", bill.str("seller_name")), &plain)?;
        s.row(vec![])?;
        s.header(&["STT", "Mã SP", "Tên sản phẩm", "ĐVT", "SL", "Đơn giá", "Thành tiền"])?;
        for (i, it) in items.iter().enumerate() {
            s.row(vec![
                ((i + 1) as i64).into(),
                it.str("product_code").into(),
                it.str("product_name").into(),
                it.str("product_unit").into(),
                it.i64("quantity").into(),
                it.f64("unit_price").into(),
                it.f64("subtotal").into(),
            ])?;
        }
        s.row(vec![])?;
        let pad = || vec![Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty];
        let mut r = pad();
        r.extend([Cell::from("Tạm tính"), or_f64(bill, "subtotal_amount", "total_amount").into()]);
        s.row(r)?;
        let mut r = pad();
        r.extend([
            Cell::from(format!("Chiết khấu {}%", fmt_percent(bill.f64("discount_percent")))),
            bill.f64("discount_amount").into(),
        ]);
        s.row(r)?;
        let mut r = pad();
        r.extend([Cell::from("Tổng cộng"), bill.f64("total_amount").into()]);
        s.row(r)?;
        s.finish()?;
    }
    let name = format!("{}.xlsx", bill.str("code"));
    Ok(attachment(wb.save_to_buffer()?, &name, XLSX_MIME))
}

/// File sao lưu dạng bảng tính (4 sheet như bản Python).
pub fn backup_workbook(conn: &Connection) -> anyhow::Result<Vec<u8>> {
    let mut wb = Workbook::new();
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Sản phẩm")?;
        s.header(&["Mã SP", "Tên sản phẩm", "Loại", "ĐVT", "Đơn giá", "Tồn kho", "Ngày tạo"])?;
        for r in query(conn, "SELECT * FROM products ORDER BY id DESC", [])? {
            s.row(vec![
                r.str("code").into(),
                r.str("name").into(),
                r.str("category").into(),
                r.str("unit").into(),
                r.f64("unit_price").into(),
                r.i64("stock").into(),
                r.str("created_at").into(),
            ])?;
        }
        s.finish()?;
    }
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Hóa đơn")?;
        s.header(&["Mã hóa đơn", "Người mua", "SĐT", "Địa chỉ", "Tạm tính", "Chiết khấu %", "Tiền chiết khấu", "Tổng tiền", "Người bán", "Ngày mua"])?;
        for b in query(conn, "SELECT * FROM bills ORDER BY id DESC", [])? {
            s.row(vec![
                b.str("code").into(),
                b.str("buyer_name").into(),
                b.str("buyer_phone").into(),
                b.str("buyer_address").into(),
                or_f64(&b, "subtotal_amount", "total_amount").into(),
                b.f64("discount_percent").into(),
                b.f64("discount_amount").into(),
                b.f64("total_amount").into(),
                b.str("seller_name").into(),
                b.str("sale_date").into(),
            ])?;
        }
        s.finish()?;
    }
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Chi tiết hóa đơn")?;
        s.header(&["Mã hóa đơn", "Mã SP", "Tên SP", "ĐVT", "Số lượng", "Đơn giá", "Thành tiền"])?;
        for r in query(
            conn,
            "SELECT b.code AS bill_code, bi.product_code, bi.product_name, bi.product_unit, bi.quantity, bi.unit_price, bi.subtotal
             FROM bill_items bi JOIN bills b ON b.id = bi.bill_id ORDER BY bi.id DESC",
            [],
        )? {
            s.row(vec![
                r.str("bill_code").into(),
                r.str("product_code").into(),
                r.str("product_name").into(),
                r.str("product_unit").into(),
                r.i64("quantity").into(),
                r.f64("unit_price").into(),
                r.f64("subtotal").into(),
            ])?;
        }
        s.finish()?;
    }
    {
        let mut s = Sheet::new(wb.add_worksheet(), "Doanh thu tháng")?;
        s.header(&["Tháng", "Số hóa đơn", "Doanh thu"])?;
        for r in query(
            conn,
            "SELECT strftime('%Y-%m', sale_date) AS month, COUNT(*) AS cnt, SUM(total_amount) AS rev FROM bills GROUP BY month ORDER BY month",
            [],
        )? {
            s.row(vec![r.str("month").into(), r.i64("cnt").into(), r.f64("rev").into()])?;
        }
        s.finish()?;
    }
    Ok(wb.save_to_buffer()?)
}
