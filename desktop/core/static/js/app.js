window.APP_CSRF_TOKEN = document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') || '';

const sidebar = document.getElementById('sidebar');
const menuToggle = document.querySelector('.menu-toggle');
const sidebarClose = document.querySelector('.sidebar-close');
const sidebarOverlay = document.querySelector('.sidebar-overlay');

menuToggle?.addEventListener('click', () => {
  sidebar?.classList.toggle('open');
  document.body.classList.toggle('sidebar-open', sidebar?.classList.contains('open'));
});

sidebarClose?.addEventListener('click', () => {
  sidebar?.classList.remove('open');
  document.body.classList.remove('sidebar-open');
});

sidebarOverlay?.addEventListener('click', () => {
  sidebar?.classList.remove('open');
  document.body.classList.remove('sidebar-open');
});

// Page transitions
document.addEventListener('DOMContentLoaded', () => {
  // Move modals to body to prevent transform containment issues
  document.querySelectorAll('.modal-overlay').forEach(modal => {
    document.body.appendChild(modal);
  });

  const shell = document.querySelector('.page-shell');
  if (shell) {
    requestAnimationFrame(() => {
      shell.classList.add('page-enter-active');
    });
  }
});

// Listen to pageshow to handle browser history (back/forward)
window.addEventListener('pageshow', (event) => {
  const shell = document.querySelector('.page-shell');
  if (shell) {
    shell.classList.remove('page-exit-active');
    shell.classList.add('page-enter-active');
  }
});

// Intercept local link clicks for fade out
document.addEventListener('click', (e) => {
  const link = e.target.closest('a');
  if (!link) return;

  const href = link.getAttribute('href');
  if (!href || href.startsWith('#') || href.startsWith('javascript:') || link.target === '_blank') return;
  if (link.classList.contains('no-transition') || link.closest('.no-transition')) return;

  const url = new URL(href, window.location.href);
  if (url.origin !== window.location.origin) return;

  // Skip print, export or files downloads
  if (href.includes('/print') || href.includes('/excel') || href.includes('/export')) return;

  e.preventDefault();
  const shell = document.querySelector('.page-shell');
  if (shell) {
    shell.classList.remove('page-enter-active');
    shell.classList.add('page-exit-active');
    setTimeout(() => {
      window.location.href = href;
    }, 180); // Transition duration is 220ms, so 180ms is perfect to navigate right as it's almost invisible
  } else {
    window.location.href = href;
  }
});

// ===== Cập nhật phần mềm =====
(() => {
  const openBtn = document.getElementById('update_open_btn');
  const modal = document.getElementById('update_modal');
  if (!openBtn || !modal) return;

  const dot = document.getElementById('update_dot');
  const statusEl = document.getElementById('update_status');
  const notesEl = document.getElementById('update_notes');
  const applyBtn = document.getElementById('update_apply_btn');
  const recheckBtn = document.getElementById('update_recheck_btn');
  const closeBtn = document.getElementById('update_close_btn');
  const CACHE_KEY = 'sma_update_check';

  const readCache = () => {
    try { return JSON.parse(sessionStorage.getItem(CACHE_KEY) || 'null'); } catch (_) { return null; }
  };
  const writeCache = (data) => {
    try { sessionStorage.setItem(CACHE_KEY, JSON.stringify(data)); } catch (_) { /* bỏ qua */ }
  };

  const render = (info) => {
    dot.hidden = !(info && info.has_update && info.supported);
    applyBtn.hidden = true;
    notesEl.hidden = true;
    if (!info) return;
    if (info.error) {
      statusEl.textContent = `Phiên bản hiện tại: ${info.current}. ${info.error}`;
      return;
    }
    if (!info.has_update) {
      statusEl.textContent = `Bạn đang dùng phiên bản mới nhất (${info.current}).`;
      return;
    }
    statusEl.textContent = `Có phiên bản mới ${info.latest} (hiện tại: ${info.current}). Dữ liệu sẽ được tự động sao lưu trước khi cập nhật.`;
    if (info.notes) {
      notesEl.textContent = info.notes;
      notesEl.hidden = false;
    }
    if (info.supported) {
      applyBtn.hidden = false;
    } else {
      statusEl.textContent += ' (Chỉ cập nhật tự động được trên bản Windows đã cài đặt.)';
    }
  };

  const check = async (force = false) => {
    statusEl.textContent = 'Đang kiểm tra phiên bản mới...';
    try {
      const res = await fetch(`/update/check${force ? '?force=1' : ''}`, { headers: { Accept: 'application/json' } });
      const info = await res.json();
      writeCache(info);
      render(info);
    } catch (_) {
      statusEl.textContent = 'Không kiểm tra được bản cập nhật.';
    }
  };

  // Chờ app khởi động lại. Chỉ tải lại trang khi phiên bản đã đổi;
  // nếu cài thất bại (app cũ vẫn chạy và báo lỗi) thì hiện lỗi cho người dùng.
  const waitForRestart = (targetVersion, startedAt = Date.now()) => {
    setTimeout(async () => {
      try {
        const res = await fetch('/update/check', { cache: 'no-store' });
        if (res.ok) {
          const data = await res.json().catch(() => ({}));
          if (data.error && data.current !== targetVersion) {
            statusEl.textContent = data.error;
            applyBtn.hidden = false;
            applyBtn.disabled = false;
            recheckBtn.disabled = false;
            window.UI?.toast(data.error, 'error');
            return;
          }
          if (data.current === targetVersion) {
            try { sessionStorage.removeItem(CACHE_KEY); } catch (_) { /* bỏ qua */ }
            window.location.reload();
            return;
          }
        }
      } catch (_) { /* app đang khởi động lại */ }
      if (Date.now() - startedAt > 120000) {
        statusEl.textContent = 'App chưa mở lại. Hãy mở lại SonMinhAnh.exe, sau đó tải lại trang này.';
        return;
      }
      waitForRestart(targetVersion, startedAt);
    }, 2000);
  };

  const apply = async () => {
    const ok = window.UI
      ? await UI.confirm('Cập nhật sẽ đóng app và mở lại sau ít giây.\nDữ liệu được sao lưu tự động trước khi cập nhật.', { okText: 'Cập nhật ngay', title: 'Cập nhật phần mềm' })
      : confirm('Cập nhật sẽ đóng app và mở lại sau ít giây. Tiếp tục?');
    if (!ok) return;
    applyBtn.disabled = true;
    recheckBtn.disabled = true;
    statusEl.textContent = 'Đang sao lưu dữ liệu và tải bản cập nhật, vui lòng không tắt máy...';
    try {
      const res = await fetch('/update/apply', {
        method: 'POST',
        headers: { 'X-CSRF-Token': window.APP_CSRF_TOKEN, Accept: 'application/json' },
      });
      const data = await res.json().catch(() => ({}));
      if (!res.ok || !data.ok) throw new Error(data.error || 'Cập nhật thất bại.');
      statusEl.textContent = `Đang cài phiên bản ${data.version}. App sẽ tự mở lại sau ít giây...`;
      applyBtn.hidden = true;
      setTimeout(() => waitForRestart(data.version), 4000);
    } catch (err) {
      statusEl.textContent = err.message;
      applyBtn.disabled = false;
      recheckBtn.disabled = false;
    }
  };

  const openModal = () => {
    modal.hidden = false;
    const cached = readCache();
    if (cached) render(cached); else check();
  };
  const closeModal = () => { if (!applyBtn.disabled) modal.hidden = true; };

  openBtn.addEventListener('click', openModal);
  closeBtn.addEventListener('click', closeModal);
  modal.addEventListener('click', (e) => { if (e.target === modal) closeModal(); });
  recheckBtn.addEventListener('click', () => check(true));
  applyBtn.addEventListener('click', apply);

  // Kiểm tra ngầm 1 lần mỗi phiên để hiện chấm báo có bản mới
  const cached = readCache();
  if (cached) render(cached);
  else setTimeout(() => check(), 1500);
})();
