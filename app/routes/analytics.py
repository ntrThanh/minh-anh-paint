from datetime import datetime, timedelta
from flask import Blueprint, render_template, request
from ..services.analytics_service import get_analytics_range

analytics_bp = Blueprint('analytics', __name__, url_prefix='/analytics')


@analytics_bp.route('')
def index():
    date_from = request.args.get('date_from', (datetime.now() - timedelta(days=30)).strftime('%Y-%m-%d'))
    date_to = request.args.get('date_to', datetime.now().strftime('%Y-%m-%d'))
    daily, top_products, summary = get_analytics_range(date_from, date_to)
    return render_template('analytics.html', date_from=date_from, date_to=date_to, daily=daily, top_products=top_products, summary=summary)
