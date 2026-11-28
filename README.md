# Sơn Minh Anh — Quản lý bán sơn (app máy tính)

App máy tính viết bằng **Rust + Tauri**: một tiến trình duy nhất chạy server nội bộ (axum + SQLite)
và hiển thị giao diện trong cửa sổ riêng (WebView2 trên Windows / WebKitGTK trên Linux).
Không cần cài Python, không cần mở trình duyệt.

## Cấu trúc

```
desktop/
  core/                 # Lõi ứng dụng (thư viện Rust sma-core)
    src/db.rs           # Schema SQLite + nâng cấp DB tự động (tương thích DB bản Python cũ)
    src/routes/         # Sản phẩm, hóa đơn, thống kê, sao lưu, cập nhật
    src/services/       # Thống kê, sao lưu/khôi phục, xuất Excel
    src/session.rs      # CSRF + thông báo
    templates/ static/  # Giao diện (Jinja/minijinja, CSS, JS) — nhúng sẵn vào file chạy
    tests/smoke.rs      # Kiểm thử toàn bộ chức năng
  src-tauri/            # Vỏ app: cửa sổ, bộ cập nhật, bộ cài
    tauri.conf.json
app/                    # Bản Python/Flask cũ (chỉ để tham khảo, sẽ xóa)
```

Dữ liệu người dùng (không nằm trong thư mục cài đặt, cập nhật/cài lại không mất):
- Windows: `%APPDATA%\SonMinhAnh\` (`minhanh.db`, `backup\`)
- Linux: `~/.local/share/SonMinhAnh/`

## Phát triển

```bash
cd desktop
cargo test -p sma-core                      # chạy toàn bộ kiểm thử
cargo run -p sma-core --bin sma-server      # chạy server, mở http://127.0.0.1:47391 trên trình duyệt
```

Chạy cửa sổ app thật (cần thư viện hệ thống, Linux: `sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev`):
```bash
cd desktop
npx @tauri-apps/cli@^2 dev
npx @tauri-apps/cli@^2 build                # tạo bộ cài trong desktop/target/release/bundle/
```

Quy ước khi sửa DB: chỉ **thêm** bảng/cột trong `desktop/core/src/db.rs` (`ADDED_COLUMNS`),
không xóa/đổi tên, và tăng `SCHEMA_VERSION`. App cũ gặp DB mới hơn sẽ từ chối mở thay vì ghi sai.

## Thiết lập một lần (khóa ký số cho bộ cập nhật)

Mỗi bản phát hành được ký số; app chỉ cài bản có chữ ký đúng.

1. Tạo cặp khóa (giữ file khóa + mật khẩu thật cẩn thận, **mất là không cập nhật được nữa**):
   ```bash
   npx @tauri-apps/cli@^2 signer generate -w ~/.tauri/son-minh-anh.key
   ```
2. Dán nội dung file `~/.tauri/son-minh-anh.key.pub` vào `plugins.updater.pubkey` trong `desktop/src-tauri/tauri.conf.json`.
3. Trên GitHub: *Settings → Secrets and variables → Actions*, thêm:
   - `TAURI_SIGNING_PRIVATE_KEY` = nội dung file `~/.tauri/son-minh-anh.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = mật khẩu đã đặt

## Phát hành bản mới

Trang tải ứng dụng cho người dùng nằm ở `docs/index.html`. Để bật GitHub Pages,
vào **Settings → Pages**, chọn **Deploy from a branch**, nhánh **main** và thư mục
**/docs**. Trang tự lấy bản phát hành mới nhất và dẫn tới file cài đặt trên GitHub Releases.

```bash
git tag v2.1.0
git push origin v2.1.0
```
GitHub Actions (`.github/workflows/release.yml`) chạy test → build Windows + Linux → ký số → tạo Release gồm:
- `SonMinhAnh_2.1.0_x64-setup.exe` — bộ cài Windows (không cần quyền admin)
- `SonMinhAnh_2.1.0_amd64.AppImage` / `.deb` — Linux
- `latest.json` + các file `.sig` — cho bộ cập nhật trong app

## Khách hàng cập nhật thế nào

Bấm **"Cập nhật phần mềm"** (cuối thanh menu) → **"Cập nhật ngay"**. App sẽ:
1. Kiểm tra toàn vẹn dữ liệu (`PRAGMA integrity_check`) và sao lưu `backup\truoc_cap_nhat_<phiên bản>_<giờ>.db`
2. Tải bộ cài mới, **kiểm tra chữ ký số**
3. Cài ở chế độ tự động rồi mở lại app — thư mục dữ liệu không bị đụng tới

## Chuyển từ bản Python cũ (làm 1 lần)

1. Chạy `SonMinhAnh_x.y.z_x64-setup.exe`
2. Mở app → **Cài đặt → Sao lưu dữ liệu → Nhập dữ liệu từ bản cũ** → chọn `SonMinhAnh\data\minhanh.db` của bản cũ.
   (Dữ liệu được kiểm tra trước khi nhập; dữ liệu hiện tại luôn được sao lưu trước.)

## Sao lưu & khôi phục

- Tự động mỗi 3 ngày + nút "Sao lưu ngay": tạo `.xlsx` (để xem) và `.db` (bản đầy đủ để khôi phục).
- Giữ 30 bản `.db` gần nhất. Nên chép định kỳ thư mục `backup\` ra USB / Google Drive.
- Trang Sao lưu có nút **Khôi phục** cho từng bản `.db`.
