import os
import shutil
import sqlite3
import sys
import threading
import time
from datetime import datetime
from flask import current_app
import openpyxl
from .export_service import style_header, auto_width

_scheduler_started = False


def ensure_runtime_directories(app):
    if getattr(sys, 'frozen', False):
        # Bản đóng gói: dữ liệu nằm trong thư mục data/ cạnh file .exe.
        # Bản cập nhật KHÔNG BAO GIỜ được ghi đè thư mục này.
        app_dir = os.path.dirname(sys.executable)
        data_dir = os.path.join(app_dir, 'data')
        app.config['BACKUP_DIR'] = os.path.join(data_dir, 'backup')
        app.config['SEED_DB'] = os.path.join(getattr(sys, '_MEIPASS', app_dir), 'seed', 'minhanh.db')
    else:
        app_dir = os.path.abspath(os.path.join(app.root_path, '..'))
        data_dir = app.instance_path
        app.config['BACKUP_DIR'] = os.path.join(app.root_path, 'backup')
        app.config['SEED_DB'] = os.path.abspath(os.path.join(app.root_path, '..', '..', 'minhanh.db'))
    os.makedirs(data_dir, exist_ok=True)
    app.config['APP_DIR'] = app_dir
    app.config['DATA_DIR'] = data_dir
    app.config['DATABASE'] = os.path.join(data_dir, 'minhanh.db')
    app.config['UPDATE_DIR'] = os.path.join(data_dir, 'update')
    os.makedirs(app.config['BACKUP_DIR'], exist_ok=True)


def copy_seed_database(app):
    target = app.config['DATABASE']
    seed = app.config['SEED_DB']
    if not os.path.exists(target) and os.path.exists(seed):
        shutil.copy2(seed, target)


def create_backup_file(app, is_manual=False):
    database = app.config['DATABASE']
    backup_dir = app.config['BACKUP_DIR']
    filename = f"sao_luu_{datetime.now().strftime('%Y_%m_%d_%H_%M')}.xlsx"
    filepath = os.path.join(backup_dir, filename)

    conn = sqlite3.connect(database)
    conn.row_factory = sqlite3.Row

    wb = openpyxl.Workbook()

    ws1 = wb.active
    ws1.title = 'Sản phẩm'
    ws1.append(['Mã SP', 'Tên sản phẩm', 'Loại', 'Đơn giá', 'Tồn kho', 'Ngày tạo'])
    style_header(ws1, 1, 6)
    for row in conn.execute('SELECT * FROM products ORDER BY id DESC'):
        ws1.append([row['code'], row['name'], row['category'], row['unit_price'], row['stock'], row['created_at']])
    auto_width(ws1)

    ws2 = wb.create_sheet('Hóa đơn')
    ws2.append(['Mã hóa đơn', 'Người mua', 'SĐT', 'Tạm tính', 'Chiết khấu %', 'Tiền chiết khấu', 'Tổng tiền', 'Người bán', 'Ngày mua'])
    style_header(ws2, 1, 9)
    for row in conn.execute('SELECT * FROM bills ORDER BY id DESC'):
        ws2.append([
            row['code'],
            row['buyer_name'],
            row['buyer_phone'],
            row['subtotal_amount'] or row['total_amount'],
            row['discount_percent'] or 0,
            row['discount_amount'] or 0,
            row['total_amount'],
            row['seller_name'],
            row['sale_date'],
        ])
    auto_width(ws2)

    ws3 = wb.create_sheet('Chi tiết hóa đơn')
    ws3.append(['Mã hóa đơn', 'Mã SP', 'Tên SP', 'Số lượng', 'Đơn giá', 'Thành tiền'])
    style_header(ws3, 1, 6)
    for row in conn.execute('''
        SELECT b.code AS bill_code, bi.product_code, bi.product_name, bi.quantity, bi.unit_price, bi.subtotal
        FROM bill_items bi
        JOIN bills b ON b.id = bi.bill_id
        ORDER BY bi.id DESC
    '''):
        ws3.append([row['bill_code'], row['product_code'], row['product_name'], row['quantity'], row['unit_price'], row['subtotal']])
    auto_width(ws3)

    ws4 = wb.create_sheet('Doanh thu tháng')
    ws4.append(['Tháng', 'Số hóa đơn', 'Doanh thu'])
    style_header(ws4, 1, 3)
    for row in conn.execute('''
        SELECT strftime('%Y-%m', sale_date) AS month, COUNT(*) AS cnt, SUM(total_amount) AS rev
        FROM bills
        GROUP BY month
        ORDER BY month
    '''):
        ws4.append([row['month'], row['cnt'], row['rev']])
    auto_width(ws4)

    wb.save(filepath)
    size = os.path.getsize(filepath)
    conn.execute('INSERT INTO backup_log (filename, file_size, is_manual) VALUES (?, ?, ?)', [filename, size, 1 if is_manual else 0])
    conn.execute('INSERT OR REPLACE INTO settings (key, value) VALUES (?, ?)', ['last_backup', datetime.now().isoformat()])
    conn.commit()
    conn.close()
    return filename


def check_and_auto_backup(app):
    conn = sqlite3.connect(app.config['DATABASE'])
    conn.row_factory = sqlite3.Row
    row = conn.execute("SELECT value FROM settings WHERE key='last_backup'").fetchone()
    conn.close()
    last_value = row['value'] if row and row['value'] else ''

    if not last_value:
        create_backup_file(app, is_manual=False)
        return

    try:
        last_dt = datetime.fromisoformat(last_value)
        if (datetime.now() - last_dt).days >= app.config['BACKUP_INTERVAL_DAYS']:
            create_backup_file(app, is_manual=False)
    except Exception:
        create_backup_file(app, is_manual=False)


def _schedule_worker(app):
    while True:
        time.sleep(3600)
        with app.app_context():
            try:
                check_and_auto_backup(app)
            except Exception as exc:
                print(f'Lỗi lịch sao lưu: {exc}')


def start_backup_scheduler(app):
    global _scheduler_started
    if _scheduler_started:
        return
    _scheduler_started = True
    with app.app_context():
        try:
            check_and_auto_backup(app)
        except Exception as exc:
            print(f'Lỗi kiểm tra sao lưu ban đầu: {exc}')
    thread = threading.Thread(target=_schedule_worker, args=(app,), daemon=True)
    thread.start()
