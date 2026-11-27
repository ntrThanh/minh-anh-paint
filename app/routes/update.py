from flask import Blueprint, current_app, jsonify, request

from ..services.update_service import UpdateError, apply_update, check_for_update
from ..utils.auth import validate_csrf_from_header

update_bp = Blueprint('update', __name__, url_prefix='/update')


@update_bp.route('/check')
def check():
    force = request.args.get('force') == '1'
    return jsonify(check_for_update(force=force))


@update_bp.route('/apply', methods=['POST'])
def apply():
    validate_csrf_from_header()
    try:
        version = apply_update(current_app._get_current_object())
    except UpdateError as exc:
        return jsonify({'ok': False, 'error': str(exc)}), 400
    except Exception as exc:  # không để app sập vì lỗi bất ngờ
        current_app.logger.exception('Cập nhật thất bại')
        return jsonify({'ok': False, 'error': f'Cập nhật thất bại: {exc}'}), 500
    return jsonify({'ok': True, 'version': version})
