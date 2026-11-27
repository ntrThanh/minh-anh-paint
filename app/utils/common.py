from datetime import datetime
from ..database import query_db


def next_code(prefix, table, column):
    """Sinh mã kế tiếp dựa trên số lớn nhất đã dùng (không phụ thuộc dòng cuối)."""
    row = query_db(
        f'''
        SELECT MAX(CAST(SUBSTR({column}, ?) AS INTEGER))
        FROM {table}
        WHERE {column} LIKE ?
        ''',
        [len(prefix) + 1, f'{prefix}%'],
        one=True,
    )
    num = (row[0] or 0) + 1 if row else 1
    return f'{prefix}{num:04d}'


def format_currency(value):
    try:
        return f"{float(value):,.0f} đ"
    except (TypeError, ValueError):
        return '0 đ'


def format_number(value):
    try:
        return f"{float(value):,.0f}"
    except (TypeError, ValueError):
        return '0'


def parse_datetime_local(value):
    if not value:
        return datetime.now().strftime('%Y-%m-%dT%H:%M')
    return value
