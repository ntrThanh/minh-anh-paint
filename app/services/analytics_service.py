from datetime import datetime, timedelta
from ..database import query_db


def get_dashboard_stats():
    today = datetime.now().strftime('%Y-%m-%d')
    month = datetime.now().strftime('%Y-%m')
    stats = {
        'total_products': query_db('SELECT COUNT(*) AS c FROM products', one=True)['c'],
        'total_bills': query_db('SELECT COUNT(*) AS c FROM bills', one=True)['c'],
        'revenue_today': query_db('SELECT COALESCE(SUM(total_amount),0) AS s FROM bills WHERE DATE(sale_date)=?', [today], one=True)['s'],
        'revenue_month': query_db("SELECT COALESCE(SUM(total_amount),0) AS s FROM bills WHERE strftime('%Y-%m', sale_date)=?", [month], one=True)['s'],
        'low_stock_count': query_db('SELECT COUNT(*) AS c FROM products WHERE stock <= 10', one=True)['c'],
    }

    recent_bills = query_db('''
        SELECT id, code, buyer_name, total_amount, sale_date, seller_name
        FROM bills ORDER BY id DESC LIMIT 6
    ''')

    top_products = query_db('''
        SELECT p.name, SUM(bi.quantity) AS total_qty, SUM(bi.subtotal) AS total_rev
        FROM bill_items bi
        JOIN products p ON p.id = bi.product_id
        GROUP BY bi.product_id
        ORDER BY total_qty DESC
        LIMIT 5
    ''')

    days = [datetime.now() - timedelta(days=i) for i in range(6, -1, -1)]
    rows = query_db(
        '''
        SELECT DATE(sale_date) AS day, COALESCE(SUM(total_amount),0) AS s
        FROM bills
        WHERE sale_date >= ?
        GROUP BY day
        ''',
        [days[0].strftime('%Y-%m-%d')]
    )
    revenue_by_day = {row['day']: row['s'] for row in rows}
    daily_revenue = [
        {'label': day.strftime('%d/%m'), 'amount': revenue_by_day.get(day.strftime('%Y-%m-%d'), 0)}
        for day in days
    ]

    return stats, recent_bills, top_products, daily_revenue


def get_analytics_range(date_from, date_to):
    daily = query_db('''
        SELECT DATE(sale_date) AS day, COUNT(*) AS count, SUM(total_amount) AS revenue
        FROM bills
        WHERE DATE(sale_date) BETWEEN ? AND ?
        GROUP BY day
        ORDER BY day
    ''', [date_from, date_to])

    top_products = query_db('''
        SELECT bi.product_name, SUM(bi.quantity) AS qty, SUM(bi.subtotal) AS revenue
        FROM bill_items bi
        JOIN bills b ON b.id = bi.bill_id
        WHERE DATE(b.sale_date) BETWEEN ? AND ?
        GROUP BY bi.product_id
        ORDER BY qty DESC
        LIMIT 10
    ''', [date_from, date_to])

    summary = query_db('''
        SELECT COALESCE(SUM(total_amount),0) AS total_revenue, COUNT(*) AS total_bills
        FROM bills
        WHERE DATE(sale_date) BETWEEN ? AND ?
    ''', [date_from, date_to], one=True)

    return daily, top_products, summary
