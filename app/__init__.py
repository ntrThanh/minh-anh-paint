import os
import secrets
from flask import Flask, redirect, url_for
from datetime import datetime
from .config import Config
from .database import close_db, init_db
from .routes.dashboard import dashboard_bp
from .routes.products import products_bp
from .routes.bills import bills_bp
from .routes.analytics import analytics_bp
from .routes.backup import backup_bp
from .routes.update import update_bp
from .version import __version__
from .utils.auth import ensure_csrf_token
from .services.backup_service import start_backup_scheduler, ensure_runtime_directories, copy_seed_database


def _load_or_create_secret_key(data_dir):
    """Giữ SECRET_KEY cố định giữa các lần khởi động (tránh lỗi CSRF sau khi app tự mở lại)."""
    path = os.path.join(data_dir, 'secret_key')
    try:
        with open(path, 'r', encoding='utf-8') as fh:
            key = fh.read().strip()
        if key:
            return key
    except OSError:
        pass
    key = secrets.token_hex(32)
    with open(path, 'w', encoding='utf-8') as fh:
        fh.write(key)
    return key


def create_app():
    app = Flask(__name__, instance_relative_config=True)
    app.config.from_object(Config)

    ensure_runtime_directories(app)
    if not os.environ.get('SECRET_KEY'):
        app.config['SECRET_KEY'] = _load_or_create_secret_key(app.config['DATA_DIR'])
    copy_seed_database(app)
    init_db(app)

    app.teardown_appcontext(close_db)

    @app.before_request
    def set_csrf_token():
        ensure_csrf_token()

    @app.context_processor
    def inject_globals():
        return {'now': datetime.now(), 'app_version': __version__}

    @app.route('/')
    def home():
        return redirect(url_for('dashboard.index'))

    app.register_blueprint(dashboard_bp)
    app.register_blueprint(products_bp)
    app.register_blueprint(bills_bp)
    app.register_blueprint(analytics_bp)
    app.register_blueprint(backup_bp)
    app.register_blueprint(update_bp)

    start_backup_scheduler(app)
    return app
