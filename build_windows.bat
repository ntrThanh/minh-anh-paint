@echo off
setlocal
if not exist "venv" (
  echo Dang tao moi truong ao venv...
  python -m venv venv
)

echo Dang cai dat cac thu vien can thiet...
.\venv\Scripts\python.exe -m pip install -r requirements.txt
.\venv\Scripts\python.exe -m pip install pyinstaller

echo Dang dong goi ung dung bang PyInstaller (onedir & noconsole)...
.\venv\Scripts\python.exe -m PyInstaller --noconfirm SonMinhAnh.spec

echo.
echo ====================================================================
echo DONG GOI UNG DUNG HOAN TAT!
echo.
echo 1. Thu muc chua ung dung va tai nguyen:
echo    dist\SonMinhAnh
echo.
echo 2. File chay chính (.exe):
echo    dist\SonMinhAnh\SonMinhAnh.exe
echo    (Chay an duoi nen, mo ngay trinh duyet, khong hien cua so den CMD)
echo.
echo 3. De dat ung dung o bat cu dau (nhu Desktop):
echo    - Click chuot phai vao file dist\SonMinhAnh\SonMinhAnh.exe
echo    - Chon "Send to" -> "Desktop (create shortcut)"
echo    - Ban co the copy va doi ten Shortcut do de mo o bat ky dau.
echo.
echo 4. Du lieu database va backup cua ban nam tai:
echo    dist\SonMinhAnh\data\
echo ====================================================================
pause
