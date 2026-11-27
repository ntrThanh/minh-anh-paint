"""Tự cập nhật app (bản Windows đóng gói) từ GitHub Releases.

Luồng: kiểm tra release mới nhất -> sao lưu dữ liệu -> tải zip + kiểm tra SHA256
-> giải nén vào data/update/new -> chạy updater.ps1 (chờ app thoát, chép đè file,
mở lại app) -> app hiện tại tự thoát. Thư mục data/ không bao giờ bị ghi đè.
"""
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import threading
import time
import urllib.error
import urllib.request
import zipfile
from datetime import datetime

from ..version import __version__
from .backup_service import create_backup_file

GITHUB_REPO = 'ntrThanh/minh-anh-paint'
ASSET_NAME = 'SonMinhAnh-win64.zip'
EXE_NAME = 'SonMinhAnh.exe'
LATEST_URL = f'https://api.github.com/repos/{GITHUB_REPO}/releases/latest'
USER_AGENT = 'SonMinhAnh-Updater'
CACHE_SECONDS = 3600

_cache = {'at': 0.0, 'data': None}
_apply_lock = threading.Lock()


class UpdateError(Exception):
    pass


def parse_version(value):
    """'v1.2.3' / '1.2.3-dev' -> (1, 2, 3). Không hợp lệ -> (0,)."""
    core = str(value or '').strip().lstrip('vV').split('-')[0].split('+')[0]
    try:
        return tuple(int(part) for part in core.split('.'))
    except ValueError:
        return (0,)


def is_newer(latest, current):
    return parse_version(latest) > parse_version(current)


def is_update_supported():
    return bool(getattr(sys, 'frozen', False)) and os.name == 'nt'


def _http_get(url, timeout=15, accept='application/vnd.github+json'):
    req = urllib.request.Request(url, headers={'User-Agent': USER_AGENT, 'Accept': accept})
    return urllib.request.urlopen(req, timeout=timeout)


def get_latest_release(force=False):
    now = time.time()
    if not force and _cache['data'] and now - _cache['at'] < CACHE_SECONDS:
        return _cache['data']

    try:
        with _http_get(LATEST_URL, timeout=10) as resp:
            payload = json.loads(resp.read().decode('utf-8'))
    except urllib.error.HTTPError as exc:
        if exc.code == 404:
            raise UpdateError('Chưa có bản phát hành nào trên GitHub.') from exc
        raise UpdateError(f'GitHub trả lỗi {exc.code}.') from exc
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise UpdateError('Không kết nối được tới GitHub. Kiểm tra mạng Internet.') from exc

    assets = {a.get('name'): a.get('browser_download_url') for a in payload.get('assets', [])}
    data = {
        'version': str(payload.get('tag_name', '')).lstrip('vV'),
        'name': payload.get('name') or payload.get('tag_name', ''),
        'notes': payload.get('body') or '',
        'published_at': payload.get('published_at') or '',
        'zip_url': assets.get(ASSET_NAME),
        'sha_url': assets.get(ASSET_NAME + '.sha256'),
    }
    _cache.update(at=now, data=data)
    return data


def check_for_update(force=False):
    result = {
        'current': __version__,
        'supported': is_update_supported(),
        'has_update': False,
        'latest': None,
        'notes': '',
        'error': None,
    }
    try:
        latest = get_latest_release(force=force)
    except UpdateError as exc:
        result['error'] = str(exc)
        return result
    result['latest'] = latest['version']
    result['notes'] = latest['notes']
    result['has_update'] = bool(latest['zip_url']) and is_newer(latest['version'], __version__)
    return result


def _backup_database(app, label):
    """Sao lưu an toàn file SQLite (kể cả khi đang ở chế độ WAL)."""
    stamp = datetime.now().strftime('%Y_%m_%d_%H_%M_%S')
    target = os.path.join(app.config['BACKUP_DIR'], f'truoc_cap_nhat_{label}_{stamp}.db')
    src = sqlite3.connect(app.config['DATABASE'])
    dst = sqlite3.connect(target)
    try:
        src.backup(dst)
    finally:
        dst.close()
        src.close()
    return target


def _download(url, target):
    try:
        with _http_get(url, timeout=60, accept='application/octet-stream') as resp, open(target, 'wb') as fh:
            shutil.copyfileobj(resp, fh, length=1024 * 1024)
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise UpdateError('Tải bản cập nhật thất bại. Kiểm tra mạng và thử lại.') from exc


def _sha256(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def _verify_checksum(zip_path, sha_url):
    if not sha_url:
        raise UpdateError('Bản phát hành thiếu file kiểm tra SHA256, hủy cập nhật.')
    sha_file = zip_path + '.sha256'
    _download(sha_url, sha_file)
    with open(sha_file, 'r', encoding='utf-8-sig') as fh:
        expected = fh.read().strip().split()[0].lower()
    if _sha256(zip_path).lower() != expected:
        raise UpdateError('File tải về bị lỗi (sai SHA256), hủy cập nhật.')


def _find_app_root(extract_dir):
    for root, _dirs, files in os.walk(extract_dir):
        if EXE_NAME in files:
            return root
    raise UpdateError(f'Gói cập nhật không chứa {EXE_NAME}.')


UPDATER_PS1 = r'''param(
  [int]$ProcId,
  [string]$Src,
  [string]$Dst,
  [string]$Exe,
  [string]$Log
)
function Write-Log($msg) {
  $line = "[{0}] {1}" -f (Get-Date -Format 'yyyy-MM-dd HH:mm:ss'), $msg
  Add-Content -LiteralPath $Log -Value $line -Encoding UTF8
}
Write-Log "Bat dau cap nhat. Cho tien trinh $ProcId thoat..."
try { Wait-Process -Id $ProcId -Timeout 90 -ErrorAction SilentlyContinue } catch {}
Start-Sleep -Seconds 1
Write-Log "Chep file moi tu '$Src' sang '$Dst'"
& robocopy "$Src" "$Dst" /E /R:10 /W:1 /NFL /NDL /NP /NJH /NJS | Out-Null
$code = $LASTEXITCODE
Write-Log "robocopy exit code: $code"
if ($code -ge 8) {
  Write-Log "LOI: chep file that bai, app se chay lai phien ban cu."
} else {
  Write-Log "Cap nhat thanh cong."
}
Start-Process -FilePath $Exe -WorkingDirectory $Dst
Start-Sleep -Seconds 2
try { Remove-Item -LiteralPath $Src -Recurse -Force -ErrorAction SilentlyContinue } catch {}
'''


def _launch_updater(app, new_root):
    update_dir = app.config['UPDATE_DIR']
    script = os.path.join(update_dir, 'updater.ps1')
    with open(script, 'w', encoding='utf-8-sig') as fh:
        fh.write(UPDATER_PS1)

    flags = 0
    for name in ('DETACHED_PROCESS', 'CREATE_NEW_PROCESS_GROUP', 'CREATE_BREAKAWAY_FROM_JOB'):
        flags |= getattr(subprocess, name, 0)

    args = [
        'powershell.exe', '-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden',
        '-File', script,
        '-ProcId', str(os.getpid()),
        '-Src', new_root,
        '-Dst', app.config['APP_DIR'],
        '-Exe', sys.executable,
        '-Log', os.path.join(update_dir, 'update.log'),
    ]
    try:
        subprocess.Popen(
            args,
            creationflags=flags,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            close_fds=True,
        )
    except OSError:
        # Một số máy chặn CREATE_BREAKAWAY_FROM_JOB -> thử lại không có cờ này
        flags &= ~getattr(subprocess, 'CREATE_BREAKAWAY_FROM_JOB', 0)
        subprocess.Popen(
            args,
            creationflags=flags,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            close_fds=True,
        )


def apply_update(app):
    """Chuẩn bị bản mới và hẹn tắt app. Trả về version sẽ cài."""
    if not is_update_supported():
        raise UpdateError('Chỉ cập nhật tự động được trên bản Windows đã đóng gói.')
    if not _apply_lock.acquire(blocking=False):
        raise UpdateError('Đang cập nhật, vui lòng chờ.')

    try:
        latest = get_latest_release(force=True)
        if not latest['zip_url'] or not is_newer(latest['version'], __version__):
            raise UpdateError('Bạn đang dùng phiên bản mới nhất.')

        # 1. Sao lưu dữ liệu trước khi đụng vào bất cứ thứ gì
        _backup_database(app, __version__)
        create_backup_file(app, is_manual=True)

        # 2. Tải và kiểm tra gói cập nhật
        update_dir = app.config['UPDATE_DIR']
        shutil.rmtree(update_dir, ignore_errors=True)
        os.makedirs(update_dir, exist_ok=True)
        zip_path = os.path.join(update_dir, ASSET_NAME)
        _download(latest['zip_url'], zip_path)
        _verify_checksum(zip_path, latest['sha_url'])

        extract_dir = os.path.join(update_dir, 'new')
        try:
            with zipfile.ZipFile(zip_path) as zf:
                zf.extractall(extract_dir)
        except zipfile.BadZipFile as exc:
            raise UpdateError('File cập nhật không hợp lệ.') from exc
        new_root = _find_app_root(extract_dir)
        # Phòng hờ: gói cập nhật không được mang theo thư mục data/
        shutil.rmtree(os.path.join(new_root, 'data'), ignore_errors=True)
        os.remove(zip_path)

        # 3. Chạy updater rồi tự thoát để nó chép đè file
        _launch_updater(app, new_root)
        threading.Timer(1.5, lambda: os._exit(0)).start()
        return latest['version']
    except Exception:
        _apply_lock.release()
        raise
