from flask import Blueprint, render_template, request, redirect, url_for, flash, jsonify
from ..database import query_db, execute_db
from ..utils.auth import sanitize, validate_csrf_from_form
from ..utils.common import next_code
from ..services.export_service import export_products_excel

products_bp = Blueprint('products', __name__, url_prefix='/products')


@products_bp.route('')
def index():
    search = sanitize(request.args.get('q'))
    if search:
        products = query_db(
            'SELECT * FROM products WHERE code LIKE ? OR name LIKE ? ORDER BY id DESC',
            [f'%{search}%', f'%{search}%']
        )
    else:
        products = query_db('SELECT * FROM products ORDER BY id DESC')
    return render_template('products.html', products=products, search=search)


@products_bp.route('/add', methods=['GET', 'POST'])
def add():
    if request.method == 'POST':
        validate_csrf_from_form()
        name = sanitize(request.form.get('name'))
        category = sanitize(request.form.get('category'))
        unit = sanitize(request.form.get('unit')) or ''
        unit_price = request.form.get('unit_price', '0')
        stock_raw = request.form.get('stock')

        if not name:
            flash('Tên sản phẩm không được để trống.', 'error')
            return render_template('product_form.html', product=None)

        try:
            unit_price = float(unit_price)
            stock = 10 if (stock_raw is None or str(stock_raw).strip() == '') else int(stock_raw)
        except ValueError:
            flash('Đơn giá hoặc tồn kho không hợp lệ.', 'error')
            return render_template('product_form.html', product=None)

        code = next_code('SP', 'products', 'code')
        execute_db(
            'INSERT INTO products (code, name, category, unit, unit_price, stock) VALUES (?, ?, ?, ?, ?, ?)',
            [code, name, category, unit, unit_price, stock]
        )
        flash(f'Đã thêm sản phẩm {code}.', 'success')
        return redirect(url_for('products.index'))

    return render_template('product_form.html', product=None)


@products_bp.route('/edit/<int:product_id>', methods=['GET', 'POST'])
def edit(product_id):
    product = query_db('SELECT * FROM products WHERE id=?', [product_id], one=True)
    if not product:
        flash('Sản phẩm không tồn tại.', 'error')
        return redirect(url_for('products.index'))

    if request.method == 'POST':
        validate_csrf_from_form()
        name = sanitize(request.form.get('name'))
        category = sanitize(request.form.get('category'))
        unit = sanitize(request.form.get('unit')) or ''
        unit_price = request.form.get('unit_price', '0')
        stock_raw = request.form.get('stock')

        try:
            unit_price = float(unit_price)
            stock = 10 if (stock_raw is None or str(stock_raw).strip() == '') else int(stock_raw)
        except ValueError:
            flash('Đơn giá hoặc tồn kho không hợp lệ.', 'error')
            return render_template('product_form.html', product=product)

        execute_db(
            'UPDATE products SET name=?, category=?, unit=?, unit_price=?, stock=? WHERE id=?',
            [name, category, unit, unit_price, stock, product_id]
        )
        flash('Đã cập nhật sản phẩm.', 'success')
        return redirect(url_for('products.index'))

    return render_template('product_form.html', product=product)


@products_bp.route('/delete/<int:product_id>', methods=['POST'])
def delete(product_id):
    validate_csrf_from_form()
    execute_db('DELETE FROM products WHERE id=?', [product_id])
    flash('Đã xóa sản phẩm.', 'success')
    return redirect(url_for('products.index'))


@products_bp.route('/api/search')
def search_api():
    q = sanitize(request.args.get('q'))
    rows = query_db(
        'SELECT id, code, name, unit, unit_price, stock FROM products WHERE code LIKE ? OR name LIKE ? ORDER BY name LIMIT 25',
        [f'%{q}%', f'%{q}%']
    )
    return jsonify([dict(r) for r in rows])


@products_bp.route('/export')
def export_excel():
    return export_products_excel()
