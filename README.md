# Sơn Minh Anh - phiên bản chia module

Cấu trúc:
- `app/` mã nguồn chính
- `app/routes/` các route theo chức năng
- `app/services/` logic nghiệp vụ, backup, analytics, export
- `app/utils/` helper dùng chung
- `app/templates/` giao diện
- `app/static/` CSS/JS
- `app/instance/minhanh.db` SQLite
- `app/backup/` tệp sao lưu dạng bảng tính

## Chạy nhanh
```bash
pip install -r requirements.txt
python launch.py
```

Hoặc:
```bash
python run.py
```

## Ghi chú
- Ứng dụng tự sao chép cơ sở dữ liệu mẫu vào `app/instance/minhanh.db` nếu chưa có.
- Sao lưu bảng tính tự động mỗi 3 ngày và có thể chạy tay trong giao diện.

## Đóng gói thành app

### Windows
Chạy trên máy Windows:
```bat
build_windows.bat
```

File app tạo ra tại:
```text
dist\SonMinhAnh.exe
```

Khi mở `SonMinhAnh.exe`, app sẽ tự chạy ở `http://127.0.0.1:5000` và tự mở trình duyệt. Dữ liệu được lưu cạnh file app trong thư mục `data`.

### Linux
Chạy trên máy Linux:
```bash
chmod +x build_linux.sh
./build_linux.sh
```

File app tạo ra tại:
```text
dist/SonMinhAnh
```
