import sqlite3
from flask import current_app, g


SCHEMA_SQL = '''
CREATE TABLE IF NOT EXISTS admins (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT UNIQUE NOT NULL,
    full_name TEXT NOT NULL,
    phone TEXT,
    username TEXT UNIQUE NOT NULL,
    password TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'admin',
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS products (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT UNIQUE NOT NULL,
    name TEXT NOT NULL,
    category TEXT,
    unit TEXT DEFAULT '',
    unit_price REAL NOT NULL DEFAULT 0,
    stock INTEGER DEFAULT 0,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS bills (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    code TEXT UNIQUE NOT NULL,
    buyer_name TEXT NOT NULL,
    buyer_phone TEXT,
    buyer_address TEXT DEFAULT '',
    subtotal_amount REAL NOT NULL DEFAULT 0,
    discount_percent REAL NOT NULL DEFAULT 0,
    discount_amount REAL NOT NULL DEFAULT 0,
    total_amount REAL NOT NULL DEFAULT 0,
    seller_name TEXT NOT NULL,
    sale_date DATETIME DEFAULT CURRENT_TIMESTAMP,
    created_by INTEGER,
    FOREIGN KEY (created_by) REFERENCES admins(id)
);

CREATE TABLE IF NOT EXISTS bill_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bill_id INTEGER NOT NULL,
    product_id INTEGER NOT NULL,
    product_code TEXT,
    product_name TEXT,
    product_unit TEXT DEFAULT '',
    quantity INTEGER NOT NULL DEFAULT 1,
    unit_price REAL NOT NULL DEFAULT 0,
    subtotal REAL NOT NULL DEFAULT 0,
    FOREIGN KEY (bill_id) REFERENCES bills(id) ON DELETE CASCADE,
    FOREIGN KEY (product_id) REFERENCES products(id)
);

CREATE TABLE IF NOT EXISTS backup_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    filename TEXT NOT NULL,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    file_size INTEGER DEFAULT 0,
    is_manual INTEGER DEFAULT 0
);

CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT
);

CREATE INDEX IF NOT EXISTS idx_bills_sale_date ON bills(sale_date);
CREATE INDEX IF NOT EXISTS idx_bills_buyer_phone ON bills(buyer_phone);
CREATE INDEX IF NOT EXISTS idx_bill_items_bill_id ON bill_items(bill_id);
CREATE INDEX IF NOT EXISTS idx_bill_items_product_id ON bill_items(product_id);
'''


def get_db():
    if 'db' not in g:
        g.db = sqlite3.connect(current_app.config['DATABASE'])
        g.db.row_factory = sqlite3.Row
        g.db.execute('PRAGMA foreign_keys=ON')
        g.db.execute('PRAGMA journal_mode=WAL')
    return g.db


def query_db(query, args=(), one=False):
    cur = get_db().execute(query, args)
    rows = cur.fetchall()
    cur.close()
    return (rows[0] if rows else None) if one else rows


def execute_db(query, args=()):
    db = get_db()
    cur = db.execute(query, args)
    db.commit()
    return cur


def init_db(app):
    conn = sqlite3.connect(app.config['DATABASE'])
    conn.executescript(SCHEMA_SQL)
    columns = {row[1] for row in conn.execute("PRAGMA table_info(bills)")}
    if 'subtotal_amount' not in columns:
        conn.execute('ALTER TABLE bills ADD COLUMN subtotal_amount REAL NOT NULL DEFAULT 0')
    if 'discount_percent' not in columns:
        conn.execute('ALTER TABLE bills ADD COLUMN discount_percent REAL NOT NULL DEFAULT 0')
    if 'discount_amount' not in columns:
        conn.execute('ALTER TABLE bills ADD COLUMN discount_amount REAL NOT NULL DEFAULT 0')
    if 'buyer_address' not in columns:
        conn.execute("ALTER TABLE bills ADD COLUMN buyer_address TEXT DEFAULT ''")
    # Add unit column to products if missing
    product_columns = {row[1] for row in conn.execute("PRAGMA table_info(products)")}
    if 'unit' not in product_columns:
        conn.execute("ALTER TABLE products ADD COLUMN unit TEXT DEFAULT ''")
    # Add product_unit column to bill_items if missing
    bill_item_columns = {row[1] for row in conn.execute("PRAGMA table_info(bill_items)")}
    if 'product_unit' not in bill_item_columns:
        conn.execute("ALTER TABLE bill_items ADD COLUMN product_unit TEXT DEFAULT ''")
    conn.execute("INSERT OR IGNORE INTO settings (key, value) VALUES ('last_backup', '')")
    conn.execute("INSERT OR IGNORE INTO settings (key, value) VALUES ('print_options', '{}')")
    conn.commit()
    conn.close()


def close_db(_exception=None):
    db = g.pop('db', None)
    if db is not None:
        db.close()
