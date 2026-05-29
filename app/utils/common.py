from datetime import datetime
from ..database import query_db


def next_code(prefix, table, column):
    row = query_db(f'SELECT {column} FROM {table} ORDER BY id DESC LIMIT 1', one=True)
    if row and row[0]:
        try:
            num = int(str(row[0]).replace(prefix, '')) + 1
        except ValueError:
            num = 1
    else:
        num = 1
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
