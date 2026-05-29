@echo off
setlocal
python -m pip install -r requirements.txt
python -m pip install pyinstaller
python -m PyInstaller --noconfirm --onefile --name SonMinhAnh ^
  --add-data "app\templates;app\templates" ^
  --add-data "app\static;app\static" ^
  desktop_app.py
echo.
echo Da tao app tai: dist\SonMinhAnh.exe
pause
