from flask import Flask, redirect, url_for
from datetime import datetime
from .config import Config
from .database import close_db, init_db
from .routes.dashboard import dashboard_bp
from .routes.products import products_bp
from .routes.bills import bills_bp
from .routes.analytics import analytics_bp
from .routes.backup import backup_bp
from .utils.auth import ensure_csrf_token
from .services.backup_service import start_backup_scheduler, ensure_runtime_directories, copy_seed_database


def create_app():
    app = Flask(__name__, instance_relative_config=True)
    app.config.from_object(Config)

    ensure_runtime_directories(app)
    copy_seed_database(app)
    init_db(app)

    app.teardown_appcontext(close_db)

    @app.before_request
    def set_csrf_token():
        ensure_csrf_token()

    @app.context_processor
    def inject_globals():
        return {'now': datetime.now()}

    @app.route('/')
    def home():
        return redirect(url_for('dashboard.index'))

    app.register_blueprint(dashboard_bp)
    app.register_blueprint(products_bp)
    app.register_blueprint(bills_bp)
    app.register_blueprint(analytics_bp)
    app.register_blueprint(backup_bp)

    start_backup_scheduler(app)
    return app
