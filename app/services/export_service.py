import io
import openpyxl
from openpyxl.styles import Font, PatternFill, Alignment
from openpyxl.utils import get_column_letter
from flask import send_file
from datetime import datetime
from ..database import query_db


HEADER_FILL = PatternFill('solid', fgColor='1E3A5F')
HEADER_FONT = Font(bold=True, color='FFFFFF')
HEADER_ALIGNMENT = Alignment(horizontal='center', vertical='center')


def style_header(ws, row_index, columns_count):
    for col in range(1, columns_count + 1):
        cell = ws.cell(row=row_index, column=col)
        cell.fill = HEADER_FILL
        cell.font = HEADER_FONT
        cell.alignment = HEADER_ALIGNMENT


def auto_width(ws):
    for col in ws.columns:
        max_len = 0
        letter = get_column_letter(col[0].column)
        for cell in col:
            if cell.value is not None:
                max_len = max(max_len, len(str(cell.value)))
        ws.column_dimensions[letter].width = min(max_len + 4, 42)


def workbook_response(wb, filename):
    output = io.BytesIO()
    wb.save(output)
    output.seek(0)
    return send_file(
        output,
        as_attachment=True,
        download_name=filename,
        mimetype='application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
    )


def export_products_excel():
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = 'Sản phẩm'
    headers = ['Mã SP', 'Tên sản phẩm', 'Loại', 'ĐVT', 'Đơn giá', 'Tồn kho', 'Ngày tạo']
    ws.append(headers)
    style_header(ws, 1, len(headers))

    for row in query_db('SELECT code, name, category, unit, unit_price, stock, created_at FROM products ORDER BY id DESC'):
        ws.append([row['code'], row['name'], row['category'], row['unit'] or '', row['unit_price'], row['stock'], row['created_at'][:10]])
    auto_width(ws)
    return workbook_response(wb, f'san_pham_{datetime.now().strftime("%Y%m%d_%H%M")}.xlsx')


def export_bills_excel(date_from='', date_to=''):
    sql = 'SELECT * FROM bills WHERE 1=1'
    args = []
    if date_from:
        sql += ' AND DATE(sale_date) >= ?'
        args.append(date_from)
    if date_to:
        sql += ' AND DATE(sale_date) <= ?'
        args.append(date_to)
    sql += ' ORDER BY id DESC'

    bills = query_db(sql, args)

    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = 'Hóa đơn'
    headers = ['Mã hóa đơn', 'Người mua', 'SĐT', 'Địa chỉ', 'Tạm tính', 'Chiết khấu %', 'Tiền chiết khấu', 'Tổng tiền', 'Người bán', 'Ngày mua']
    ws.append(headers)
    style_header(ws, 1, len(headers))
    for bill in bills:
        ws.append([
            bill['code'],
            bill['buyer_name'],
            bill['buyer_phone'] or '',
            bill.get('buyer_address', '') or '',
            bill['subtotal_amount'] or bill['total_amount'],
            bill['discount_percent'] or 0,
            bill['discount_amount'] or 0,
            bill['total_amount'],
            bill['seller_name'],
            bill['sale_date'][:10],
        ])
    auto_width(ws)

    ws2 = wb.create_sheet('Chi tiết hóa đơn')
    headers2 = ['Mã hóa đơn', 'Mã SP', 'Tên SP', 'ĐVT', 'Số lượng', 'Đơn giá', 'Thành tiền']
    ws2.append(headers2)
    style_header(ws2, 1, len(headers2))
    for bill in bills:
        items = query_db('SELECT * FROM bill_items WHERE bill_id=?', [bill['id']])
        for item in items:
            ws2.append([bill['code'], item['product_code'], item['product_name'], item.get('product_unit', '') or '', item['quantity'], item['unit_price'], item['subtotal']])
    auto_width(ws2)
    return workbook_response(wb, f'hoa_don_{datetime.now().strftime("%Y%m%d_%H%M")}.xlsx')


def export_bill_detail_excel(bill, items):
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = 'Hóa đơn'
    ws['A1'] = 'CỬA HÀNG SƠN MINH ANH'
    ws['A1'].font = Font(bold=True, size=16, color='1E3A5F')
    ws['A2'] = f"Mã hóa đơn: {bill['code']}"
    ws['A3'] = f"Ngày mua: {bill['sale_date'][:16]}"
    ws['A4'] = f"Người mua: {bill['buyer_name']}"
    ws['A5'] = f"SĐT: {bill['buyer_phone'] or ''}"
    ws['A6'] = f"Địa chỉ: {bill.get('buyer_address', '') or ''}"
    ws['A7'] = f"Người bán: {bill['seller_name']}"
    ws.append([])
    ws.append(['STT', 'Mã SP', 'Tên sản phẩm', 'ĐVT', 'SL', 'Đơn giá', 'Thành tiền'])
    style_header(ws, 9, 7)
    for idx, item in enumerate(items, start=1):
        ws.append([idx, item['product_code'], item['product_name'], item.get('product_unit', '') or '', item['quantity'], item['unit_price'], item['subtotal']])
    ws.append([])
    ws.append(['', '', '', '', '', 'Tạm tính', bill['subtotal_amount'] or bill['total_amount']])
    ws.append(['', '', '', '', '', f"Chiết khấu {bill['discount_percent'] or 0}%", bill['discount_amount'] or 0])
    ws.append(['', '', '', '', '', 'Tổng cộng', bill['total_amount']])
    auto_width(ws)
    return workbook_response(wb, f"{bill['code']}.xlsx")
