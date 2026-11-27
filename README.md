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

### Windows (build tay)
```bat
build_windows.bat
```
Kết quả: `dist\SonMinhAnh\SonMinhAnh.exe`. Khi mở, app chạy ở `http://127.0.0.1:5000` và tự mở trình duyệt.
Dữ liệu (DB, backup, secret key) nằm ở `dist\SonMinhAnh\data\` — bản build **không** chứa thư mục này nên không bao giờ ghi đè dữ liệu.

### Linux
```bash
chmod +x build_linux.sh
./build_linux.sh
```
Kết quả: `dist/SonMinhAnh`.

## Phát hành bản cập nhật (Windows)

1. Commit và push code lên `main` như bình thường (khách chưa nhận gì).
2. Khi muốn phát hành, tạo tag phiên bản và push:
   ```bash
   git tag v1.1.0
   git push origin v1.1.0
   ```
3. GitHub Actions (`.github/workflows/release.yml`) tự build trên Windows và tạo Release
   gồm `SonMinhAnh-win64.zip` + `SonMinhAnh-win64.zip.sha256`.
4. Trên máy khách: bấm **"Cập nhật phần mềm"** ở cuối thanh menu → **"Cập nhật ngay"**.
   App sẽ sao lưu dữ liệu (`data/backup/truoc_cap_nhat_*.db` + file Excel), tải bản mới,
   kiểm tra SHA256, tự tắt, chép đè file chương trình (giữ nguyên `data/`) rồi mở lại.
   Nhật ký: `data/update/update.log`.

Quy ước khi sửa DB: chỉ **thêm** bảng/cột trong `init_db` (`app/database.py`), không xóa/đổi tên,
để bản mới tự nâng cấp DB cũ khi khởi động.

### Cài lần đầu / chuyển từ bản cũ chưa có nút cập nhật
Tải `SonMinhAnh-win64.zip` ở trang Releases, tắt app, giải nén **đè** vào thư mục app cũ
(giữ nguyên thư mục `data\`). Từ lần sau chỉ cần bấm nút cập nhật.
