from datetime import datetime
from flask import Blueprint, render_template, request, redirect, url_for, flash, jsonify
from ..database import query_db, execute_db, get_db
from ..utils.auth import sanitize, validate_csrf_from_form, validate_csrf_from_header
from ..utils.common import next_code
from ..services.export_service import export_bills_excel, export_bill_detail_excel

bills_bp = Blueprint('bills', __name__, url_prefix='/bills')


@bills_bp.route('')
def index():
    search = sanitize(request.args.get('q'))
    date_from = sanitize(request.args.get('date_from'))
    date_to = sanitize(request.args.get('date_to'))
    seller = sanitize(request.args.get('seller'))

    where_sql = ' WHERE 1=1'
    args = []
    if search:
        where_sql += ' AND (code LIKE ? OR buyer_name LIKE ? OR buyer_phone LIKE ?)'
        args += [f'%{search}%', f'%{search}%', f'%{search}%']
    if date_from:
        where_sql += ' AND DATE(sale_date) >= ?'
        args.append(date_from)
    if date_to:
        where_sql += ' AND DATE(sale_date) <= ?'
        args.append(date_to)
    if seller:
        where_sql += ' AND seller_name LIKE ?'
        args.append(f'%{seller}%')

    bills = query_db(f'SELECT * FROM bills{where_sql} ORDER BY id DESC', args)
    return render_template(
        'bills.html',
        bills=bills,
        search=search,
        date_from=date_from,
        date_to=date_to,
        seller=seller,
    )


@bills_bp.route('/create', methods=['GET', 'POST'])
def create():
    if request.method == 'POST':
        validate_csrf_from_header()
        data = request.get_json(silent=True) or {}
        buyer_name = sanitize(data.get('buyer_name'))
        buyer_phone = sanitize(data.get('buyer_phone'))
        seller_name = sanitize(data.get('seller_name')) or 'Sơn Minh Anh'
        sale_date = sanitize(data.get('sale_date')) or datetime.now().strftime('%Y-%m-%dT%H:%M')
        items = data.get('items', [])
        try:
            discount_percent = float(data.get('discount_percent', 0) or 0)
        except (TypeError, ValueError):
            return jsonify({'error': 'Chiết khấu không hợp lệ.'}), 400
        discount_percent = min(100, max(0, discount_percent))

        if not buyer_name:
            return jsonify({'error': 'Tên người mua không được để trống.'}), 400
        if not items:
            return jsonify({'error': 'Cần ít nhất 1 sản phẩm trong hóa đơn.'}), 400

        normalized_items = []
        for item in items:
            try:
                product_id = int(item['product_id'])
                quantity = int(item.get('quantity', 0))
                unit_price = float(item.get('unit_price', 0))
            except (KeyError, TypeError, ValueError):
                return jsonify({'error': 'Thông tin sản phẩm không hợp lệ.'}), 400
            if quantity <= 0:
                return jsonify({'error': 'Số lượng sản phẩm phải lớn hơn 0.'}), 400
            if unit_price < 0:
                return jsonify({'error': 'Đơn giá sản phẩm không hợp lệ.'}), 400
            normalized_items.append({
                'product_id': product_id,
                'product_code': sanitize(item.get('product_code')),
                'product_name': sanitize(item.get('product_name')),
                'quantity': quantity,
                'unit_price': unit_price,
                'subtotal': quantity * unit_price,
            })

        subtotal_amount = sum(item['subtotal'] for item in normalized_items)
        discount_amount = subtotal_amount * discount_percent / 100
        total_amount = max(0, subtotal_amount - discount_amount)
        bill_code = next_code('HD', 'bills', 'code')
        db = get_db()
        cur = db.execute(
            '''
            INSERT INTO bills (
                code, buyer_name, buyer_phone, subtotal_amount, discount_percent,
                discount_amount, total_amount, seller_name, sale_date, created_by
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ''',
            [
                bill_code,
                buyer_name,
                buyer_phone,
                subtotal_amount,
                discount_percent,
                discount_amount,
                total_amount,
                seller_name,
                sale_date,
                None,
            ]
        )
        bill_id = cur.lastrowid

        for item in normalized_items:
            db.execute(
                '''
                INSERT INTO bill_items (bill_id, product_id, product_code, product_name, quantity, unit_price, subtotal)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                ''',
                [
                    bill_id,
                    item['product_id'],
                    item['product_code'],
                    item['product_name'],
                    item['quantity'],
                    item['unit_price'],
                    item['subtotal'],
                ]
            )
            db.execute('UPDATE products SET stock = MAX(stock - ?, 0) WHERE id=?', [item['quantity'], item['product_id']])

        db.commit()
        return jsonify({'success': True, 'bill_id': bill_id, 'bill_code': bill_code})

    reuse_bill_data = None
    reuse_from = request.args.get('reuse_from', type=int)
    if reuse_from:
        reuse_bill = query_db('SELECT * FROM bills WHERE id=?', [reuse_from], one=True)
        if reuse_bill:
            reuse_items = query_db(
                '''
                SELECT
                    bi.product_id,
                    bi.product_code,
                    bi.product_name,
                    bi.quantity,
                    bi.unit_price,
                    bi.subtotal,
                    COALESCE(p.stock, 0) AS stock
                FROM bill_items bi
                LEFT JOIN products p ON p.id = bi.product_id
                WHERE bi.bill_id=?
                ORDER BY bi.id
                ''',
                [reuse_from]
            )
            reuse_bill_data = {
                'source_code': reuse_bill['code'],
                'buyer_name': reuse_bill['buyer_name'],
                'buyer_phone': reuse_bill['buyer_phone'] or '',
                'seller_name': reuse_bill['seller_name'],
                'discount_percent': reuse_bill['discount_percent'] or 0,
                'items': [dict(item) for item in reuse_items],
            }
        else:
            flash('Hóa đơn mẫu không tồn tại.', 'error')

    return render_template(
        'create_bill.html',
        seller_name='Sơn Minh Anh',
        reuse_bill_data=reuse_bill_data,
    )


@bills_bp.route('/<int:bill_id>')
def detail(bill_id):
    bill = query_db('SELECT * FROM bills WHERE id=?', [bill_id], one=True)
    if not bill:
        flash('Hóa đơn không tồn tại.', 'error')
        return redirect(url_for('bills.index'))
    items = query_db('SELECT * FROM bill_items WHERE bill_id=?', [bill_id])
    return render_template('view_bill.html', bill=bill, items=items)


@bills_bp.route('/<int:bill_id>/print')
def print_bill(bill_id):
    bill = query_db('SELECT * FROM bills WHERE id=?', [bill_id], one=True)
    if not bill:
        flash('Hóa đơn không tồn tại.', 'error')
        return redirect(url_for('bills.index'))
    items = query_db('SELECT * FROM bill_items WHERE bill_id=?', [bill_id])
    return render_template('print_bill.html', bill=bill, items=items, empty_rows=max(15 - len(items), 0))


@bills_bp.route('/<int:bill_id>/discount', methods=['POST'])
def update_discount(bill_id):
    validate_csrf_from_form()
    try:
        discount_percent = float(request.form.get('discount_percent', 0) or 0)
    except (TypeError, ValueError):
        flash('Chiết khấu không hợp lệ.', 'error')
        return redirect(url_for('bills.detail', bill_id=bill_id))

    discount_percent = min(100, max(0, discount_percent))
    bill = query_db('SELECT id FROM bills WHERE id=?', [bill_id], one=True)
    if not bill:
        flash('Hóa đơn không tồn tại.', 'error')
        return redirect(url_for('bills.index'))

    subtotal_row = query_db('SELECT COALESCE(SUM(subtotal), 0) AS subtotal FROM bill_items WHERE bill_id=?', [bill_id], one=True)
    subtotal_amount = float(subtotal_row['subtotal'] or 0)
    discount_amount = subtotal_amount * discount_percent / 100
    total_amount = max(0, subtotal_amount - discount_amount)
    execute_db(
        'UPDATE bills SET subtotal_amount=?, discount_percent=?, discount_amount=?, total_amount=? WHERE id=?',
        [subtotal_amount, discount_percent, discount_amount, total_amount, bill_id]
    )
    flash('Đã cập nhật chiết khấu.', 'success')
    return redirect(url_for('bills.detail', bill_id=bill_id))


def _customer_bills_by_phone(phone):
    clean_phone = sanitize(phone)
    if not clean_phone:
        return []
    return query_db(
        '''
        SELECT *
        FROM bills
        WHERE TRIM(buyer_phone)=?
        ORDER BY sale_date DESC, id DESC
        ''',
        [clean_phone]
    )


@bills_bp.route('/customer-summary')
def customer_summary():
    phone = sanitize(request.args.get('phone'))
    bills = _customer_bills_by_phone(phone)
    if not phone:
        flash('Vui lòng nhập số điện thoại khách hàng.', 'error')
        return redirect(url_for('bills.index'))
    if not bills:
        flash('Không tìm thấy hóa đơn cho số điện thoại này.', 'error')
        return redirect(url_for('bills.index'))

    summary = {
        'phone': phone,
        'buyer_names': ', '.join(sorted({bill['buyer_name'] for bill in bills if bill['buyer_name']})),
        'invoice_count': len(bills),
        'subtotal_amount': sum(float(bill['subtotal_amount'] or bill['total_amount'] or 0) for bill in bills),
        'discount_amount': sum(float(bill['discount_amount'] or 0) for bill in bills),
        'total_amount': sum(float(bill['total_amount'] or 0) for bill in bills),
        'last_purchase': bills[0]['sale_date'] if bills else '',
    }
    return render_template('customer_summary.html', summary=summary, bills=bills)


@bills_bp.route('/customer-invoices/print')
def print_customer_invoices():
    phone = sanitize(request.args.get('phone'))
    bills = _customer_bills_by_phone(phone)
    if not phone:
        flash('Vui lòng nhập số điện thoại khách hàng.', 'error')
        return redirect(url_for('bills.index'))
    if not bills:
        flash('Không tìm thấy hóa đơn cho số điện thoại này.', 'error')
        return redirect(url_for('bills.index'))

    invoice_groups = []
    for bill in bills:
        items = query_db('SELECT * FROM bill_items WHERE bill_id=?', [bill['id']])
        invoice_groups.append({
            'bill': bill,
            'items': items,
            'empty_rows': max(15 - len(items), 0),
        })
    return render_template('print_customer_invoices.html', phone=phone, invoice_groups=invoice_groups)


@bills_bp.route('/delete/<int:bill_id>', methods=['POST'])
def delete(bill_id):
    validate_csrf_from_form()
    execute_db('DELETE FROM bills WHERE id=?', [bill_id])
    flash('Đã xóa hóa đơn.', 'success')
    return redirect(url_for('bills.index'))


@bills_bp.route('/export')
def export_excel():
    return export_bills_excel(request.args.get('date_from', ''), request.args.get('date_to', ''))


@bills_bp.route('/<int:bill_id>/excel')
def export_detail_excel(bill_id):
    bill = query_db('SELECT * FROM bills WHERE id=?', [bill_id], one=True)
    items = query_db('SELECT * FROM bill_items WHERE bill_id=?', [bill_id])
    if not bill:
        flash('Hóa đơn không tồn tại.', 'error')
        return redirect(url_for('bills.index'))
    return export_bill_detail_excel(bill, items)
