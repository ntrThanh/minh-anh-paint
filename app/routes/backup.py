import os
from flask import Blueprint, render_template, redirect, url_for, flash, current_app, send_file
from ..utils.auth import validate_csrf_from_form
from ..database import query_db, execute_db
from ..services.backup_service import create_backup_file

backup_bp = Blueprint('backup', __name__, url_prefix='/backup')


@backup_bp.route('')
def index():
    files = query_db('SELECT * FROM backup_log ORDER BY id DESC')
    return render_template('backup.html', files=files)


@backup_bp.route('/run', methods=['POST'])
def run():
    validate_csrf_from_form()
    try:
        filename = create_backup_file(current_app, is_manual=True)
        flash(f'Sao lưu thành công: {filename}', 'success')
    except Exception as exc:
        flash(f'Lỗi sao lưu: {exc}', 'error')
    return redirect(url_for('backup.index'))


@backup_bp.route('/download/<filename>')
def download(filename):
    if '/' in filename or '\\' in filename or '..' in filename:
        flash('Tên file không hợp lệ.', 'error')
        return redirect(url_for('backup.index'))
    filepath = os.path.join(current_app.config['BACKUP_DIR'], filename)
    if not os.path.exists(filepath):
        flash('Tệp sao lưu không tồn tại.', 'error')
        return redirect(url_for('backup.index'))
    return send_file(filepath, as_attachment=True, download_name=filename)


@backup_bp.route('/delete/<int:backup_id>', methods=['POST'])
def delete(backup_id):
    validate_csrf_from_form()
    row = query_db('SELECT filename FROM backup_log WHERE id=?', [backup_id], one=True)
    if row:
        filepath = os.path.join(current_app.config['BACKUP_DIR'], row['filename'])
        if os.path.exists(filepath):
            os.remove(filepath)
        execute_db('DELETE FROM backup_log WHERE id=?', [backup_id])
        flash('Đã xóa tệp sao lưu.', 'success')
    return redirect(url_for('backup.index'))
