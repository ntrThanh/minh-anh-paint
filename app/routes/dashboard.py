from flask import Blueprint, render_template
from ..services.analytics_service import get_dashboard_stats

dashboard_bp = Blueprint('dashboard', __name__, url_prefix='/dashboard')


@dashboard_bp.route('')
def index():
    stats, recent_bills, top_products, daily_revenue = get_dashboard_stats()
    return render_template(
        'dashboard.html',
        stats=stats,
        recent_bills=recent_bills,
        top_products=top_products,
        daily_revenue=daily_revenue,
    )
