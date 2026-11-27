/* Phản hồi giao diện dùng chung (window.UI):
 *  - UI.toast(msg, 'success'|'error'|'info')   thông báo nổi góc phải, tự ẩn
 *  - UI.busy(button, 'Đang lưu...')            nút chuyển sang trạng thái đang xử lý;
 *        trả về done('success'|'error'|'idle', 'Đã lưu') -> dấu ✓ / rung nhẹ rồi trở lại
 *  - UI.confirm(msg, {danger, okText})          hộp xác nhận đẹp thay confirm(), trả Promise<boolean>
 *  - UI.pulse(el)                               nháy nhẹ một phần tử khi giá trị thay đổi
 * Tự động:
 *  - Gợn sóng (ripple) khi bấm nút
 *  - Form có data-confirm="..." hỏi xác nhận trước khi gửi
 *  - Nút gửi form hiện vòng xoay + khóa để không bấm 2 lần
 *  - Thông báo thành công từ server hiện thành toast
 */
(function () {
  if (window.UI) return;

  const reduceMotion = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const ICONS = { success: '✓', error: '!', info: 'i' };
  const busyButtons = new Set();

  const escapeHtml = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => (
    { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]
  ));

  function toastRegion() {
    let region = document.getElementById('ui-toasts');
    if (!region) {
      region = document.createElement('div');
      region.id = 'ui-toasts';
      region.className = 'ui-toasts';
      region.setAttribute('role', 'status');
      region.setAttribute('aria-live', 'polite');
      document.body.appendChild(region);
    }
    return region;
  }

  function toast(message, type = 'success', opts = {}) {
    const duration = opts.duration ?? (type === 'error' ? 5200 : 2800);
    const el = document.createElement('div');
    el.className = `ui-toast ui-toast-${type}`;
    el.innerHTML =
      `<span class="ui-toast-icon">${ICONS[type] || 'i'}</span>` +
      `<span class="ui-toast-msg">${escapeHtml(message)}</span>` +
      '<button type="button" class="ui-toast-close" aria-label="Đóng">×</button>' +
      `<span class="ui-toast-bar" style="animation-duration:${duration}ms"></span>`;

    let timer = null;
    const close = () => {
      if (el.classList.contains('leaving')) return;
      clearTimeout(timer);
      el.classList.add('leaving');
      setTimeout(() => el.remove(), reduceMotion ? 0 : 220);
    };
    el.querySelector('.ui-toast-close').addEventListener('click', close);
    el.addEventListener('mouseenter', () => { clearTimeout(timer); el.classList.add('paused'); });
    el.addEventListener('mouseleave', () => { el.classList.remove('paused'); timer = setTimeout(close, 1600); });
    timer = setTimeout(close, duration);

    const region = toastRegion();
    region.appendChild(el);
    // Giữ tối đa 4 thông báo
    while (region.children.length > 4) region.firstElementChild.remove();
    return close;
  }

  function busy(button, label) {
    if (!button || button.dataset.uiBusy) return () => {};
    const original = button.innerHTML;
    button.style.minWidth = `${Math.ceil(button.getBoundingClientRect().width)}px`;
    button.dataset.uiBusy = '1';
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    button.classList.add('is-busy');
    button.innerHTML = `<span class="ui-spinner" aria-hidden="true"></span><span>${escapeHtml(label || 'Đang xử lý...')}</span>`;

    const restore = () => {
      button.innerHTML = original;
      button.disabled = false;
      button.classList.remove('is-busy', 'is-success', 'is-error');
      button.removeAttribute('aria-busy');
      button.style.minWidth = '';
      delete button.dataset.uiBusy;
      busyButtons.delete(restore);
    };
    busyButtons.add(restore);

    return (state = 'idle', doneLabel) => {
      button.classList.remove('is-busy');
      button.removeAttribute('aria-busy');
      if (state === 'success') {
        button.classList.add('is-success');
        button.innerHTML = `<span class="ui-check" aria-hidden="true">✓</span><span>${escapeHtml(doneLabel || 'Đã lưu')}</span>`;
        setTimeout(restore, 1700);
      } else if (state === 'error') {
        button.classList.add('is-error');
        button.innerHTML = original;
        setTimeout(restore, 650);
      } else {
        restore();
      }
    };
  }

  function confirmDialog(message, opts = {}) {
    return new Promise((resolve) => {
      const overlay = document.createElement('div');
      overlay.className = 'modal-overlay ui-confirm';
      overlay.innerHTML =
        '<div class="modal-panel" role="alertdialog" aria-modal="true">' +
        `<div class="modal-header"><h2>${escapeHtml(opts.title || 'Xác nhận')}</h2></div>` +
        `<div class="modal-body"><p class="ui-confirm-msg">${escapeHtml(message).replace(/\n/g, '<br>')}</p></div>` +
        '<div class="modal-actions">' +
        `<button type="button" class="btn btn-secondary" data-act="cancel">${escapeHtml(opts.cancelText || 'Không')}</button>` +
        `<button type="button" class="btn ${opts.danger ? 'btn-danger-solid' : 'btn-primary'}" data-act="ok">${escapeHtml(opts.okText || 'Đồng ý')}</button>` +
        '</div></div>';

      const previous = document.activeElement;
      const finish = (value) => {
        document.removeEventListener('keydown', onKey, true);
        overlay.classList.add('leaving');
        setTimeout(() => overlay.remove(), reduceMotion ? 0 : 160);
        if (previous && previous.focus) previous.focus();
        resolve(value);
      };
      const onKey = (e) => {
        if (e.key === 'Escape') { e.preventDefault(); finish(false); }
        if (e.key === 'Enter') { e.preventDefault(); finish(true); }
      };
      overlay.addEventListener('click', (e) => {
        const act = e.target.closest('[data-act]')?.dataset.act;
        if (act === 'ok') finish(true);
        else if (act === 'cancel' || e.target === overlay) finish(false);
      });
      document.addEventListener('keydown', onKey, true);
      document.body.appendChild(overlay);
      overlay.querySelector('[data-act="ok"]').focus();
    });
  }

  function pulse(el) {
    if (!el || reduceMotion) return;
    el.classList.remove('ui-pulse');
    void el.offsetWidth; // chạy lại animation
    el.classList.add('ui-pulse');
  }

  // ---- Gợn sóng khi bấm ----
  const RIPPLE_SELECTOR = '.btn, .nav-link, .settings-button, .update-button';
  document.addEventListener('pointerdown', (e) => {
    if (reduceMotion || e.button !== 0) return;
    const target = e.target.closest(RIPPLE_SELECTOR);
    if (!target || target.disabled) return;
    const rect = target.getBoundingClientRect();
    const size = Math.max(rect.width, rect.height) * 2;
    const ripple = document.createElement('span');
    ripple.className = 'ui-ripple';
    ripple.style.width = ripple.style.height = `${size}px`;
    ripple.style.left = `${e.clientX - rect.left - size / 2}px`;
    ripple.style.top = `${e.clientY - rect.top - size / 2}px`;
    target.appendChild(ripple);
    setTimeout(() => ripple.remove(), 600);
  }, { passive: true });

  // ---- Form: xác nhận + trạng thái đang gửi ----
  document.addEventListener('submit', (e) => {
    const form = e.target;
    if (!(form instanceof HTMLFormElement)) return;
    const submitter = e.submitter || form.querySelector('[type="submit"]');

    if (form.dataset.confirm && !form.dataset.confirmed) {
      e.preventDefault();
      confirmDialog(form.dataset.confirm, {
        danger: form.hasAttribute('data-danger'),
        okText: form.dataset.confirmOk,
        title: form.dataset.confirmTitle,
      }).then((ok) => {
        if (!ok) return;
        form.dataset.confirmed = '1';
        if (form.requestSubmit) form.requestSubmit(submitter && submitter.form === form ? submitter : undefined);
        else form.submit();
      });
      return;
    }
    delete form.dataset.confirmed;
    if (e.defaultPrevented || form.hasAttribute('data-no-busy')) return;
    if (submitter && submitter.tagName === 'BUTTON') {
      // Chờ trình duyệt gửi form xong rồi mới khóa nút (nút bị disable trước khi gửi sẽ mất giá trị)
      setTimeout(() => busy(submitter, submitter.dataset.busyLabel || 'Đang xử lý...'), 0);
    }
  });

  // Quay lại trang bằng nút Back: trả các nút về bình thường
  window.addEventListener('pageshow', (e) => {
    if (e.persisted) [...busyButtons].forEach((restore) => restore());
  });

  // ---- Thông báo từ server -> toast ----
  document.addEventListener('DOMContentLoaded', () => {
    document.querySelectorAll('.page-shell > .alert.success').forEach((alert) => {
      toast(alert.textContent.trim(), 'success');
      alert.remove();
    });
  });

  window.UI = { toast, busy, confirm: confirmDialog, pulse };
})();
