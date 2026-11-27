import secrets
from flask import current_app, session, request, abort


def sanitize(text):
    if text is None:
        return ''
    return str(text).strip()


def ensure_csrf_token():
    token = session.get('_csrf_token')
    if not token:
        token = secrets.token_hex(32)
        session['_csrf_token'] = token
    return token


def validate_csrf_from_form():
    if current_app.config.get('TESTING'):
        return
    form_token = request.form.get('csrf_token', '')
    if not form_token or form_token != session.get('_csrf_token'):
        abort(400, description='CSRF token không hợp lệ.')


def validate_csrf_from_header():
    if current_app.config.get('TESTING'):
        return
    header_token = request.headers.get('X-CSRF-Token', '')
    if not header_token or header_token != session.get('_csrf_token'):
        abort(400, description='CSRF token không hợp lệ.')
