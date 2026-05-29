#!/usr/bin/env bash
set -e
python3 -m pip install -r requirements.txt
python3 -m pip install pyinstaller
python3 -m PyInstaller --noconfirm --onefile --name SonMinhAnh \
  --add-data "app/templates:app/templates" \
  --add-data "app/static:app/static" \
  desktop_app.py
echo "Da tao app tai: dist/SonMinhAnh"
