# -*- mode: python ; coding: utf-8 -*-
# Build: pyinstaller --noconfirm SonMinhAnh.spec  ->  dist/SonMinhAnh/SonMinhAnh.exe
a = Analysis(
    ['desktop_app.py'],
    pathex=[],
    binaries=[],
    # KHÔNG đóng gói minhanh.db: dữ liệu thật nằm ở data/ cạnh file .exe và
    # không được để bản cập nhật ghi đè. App tự tạo DB trống nếu chưa có.
    datas=[('app/templates', 'app/templates'), ('app/static', 'app/static')],
    hiddenimports=[],
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[],
    noarchive=False,
    optimize=0,
)
pyz = PYZ(a.pure)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name='SonMinhAnh',
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    console=False,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
coll = COLLECT(
    exe,
    a.binaries,
    a.datas,
    strip=False,
    upx=True,
    upx_exclude=[],
    name='SonMinhAnh',
)
