/* Thiết lập giao diện: phóng to / thu nhỏ.
 *  - Phím tắt: Ctrl + / Ctrl - / Ctrl 0, hoặc Ctrl + lăn chuột
 *  - Nút trong menu Cài đặt
 *  - Trong app: dùng zoom gốc của WebView (server gọi cửa sổ Tauri) -> bố cục sắp xếp lại đúng
 *  - Chạy trên trình duyệt: dùng CSS zoom
 * Thiết lập lưu ở server (window.AppPrefs.save) nên giữ nguyên giữa các lần mở app.
 */
(function () {
  const STEPS = [0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2];
  const nativeZoom = !!window.APP_NATIVE_ZOOM;
  let prefs = window.APP_PREFS || { zoom: 1 };
  let zoom = Number(prefs.zoom) || 1;

  const csrf = () => window.APP_CSRF_TOKEN
    || document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') || '';

  // Gửi thay đổi lên server; các lần gọi dồn dập được gộp, chỉ gửi giá trị mới nhất
  let inflight = null;
  let pending = null;
  async function save(patch) {
    pending = { ...(pending || {}), ...patch };
    if (inflight) return inflight;
    inflight = (async () => {
      let result = null;
      while (pending) {
        const body = pending;
        pending = null;
        try {
          const res = await fetch('/settings/ui', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-CSRF-Token': csrf() },
            body: JSON.stringify(body),
          });
          result = await res.json().catch(() => null);
          if (!res.ok || !result?.ok) throw new Error(result?.error || 'Không lưu được thiết lập.');
          prefs = result.prefs;
        } catch (err) {
          window.UI?.toast(err.message || 'Không lưu được thiết lập.', 'error');
          result = null;
        }
      }
      inflight = null;
      return result;
    })();
    return inflight;
  }

  // ---- Chỉ báo mức zoom ----
  let indicator = null;
  let hideTimer = null;
  function showIndicator() {
    if (!indicator) {
      indicator = document.createElement('div');
      indicator.className = 'zoom-indicator';
      indicator.setAttribute('aria-live', 'polite');
      document.body.appendChild(indicator);
    }
    indicator.textContent = `${Math.round(zoom * 100)}%`;
    indicator.classList.remove('leaving');
    indicator.classList.add('visible');
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => indicator.classList.add('leaving'), 900);
  }

  function updateControls() {
    document.querySelectorAll('.zoom-value').forEach((el) => { el.textContent = `${Math.round(zoom * 100)}%`; });
    document.querySelectorAll('[data-zoom="out"]').forEach((el) => { el.disabled = zoom <= STEPS[0]; });
    document.querySelectorAll('[data-zoom="in"]').forEach((el) => { el.disabled = zoom >= STEPS[STEPS.length - 1]; });
  }

  function applyLocal() {
    if (!nativeZoom) document.documentElement.style.zoom = zoom === 1 ? '' : String(zoom);
    updateControls();
  }

  function setZoom(value) {
    const next = Math.min(STEPS[STEPS.length - 1], Math.max(STEPS[0], Math.round(value * 100) / 100));
    if (next === zoom) { showIndicator(); return; }
    zoom = next;
    applyLocal();
    showIndicator();
    save({ zoom });
  }

  function step(direction) {
    if (direction > 0) setZoom(STEPS.find((s) => s > zoom + 0.001) ?? zoom);
    else setZoom([...STEPS].reverse().find((s) => s < zoom - 0.001) ?? zoom);
  }

  // ---- Phím tắt ----
  document.addEventListener('keydown', (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const k = e.key;
    if (k === '+' || k === '=' || e.code === 'NumpadAdd') { e.preventDefault(); step(1); }
    else if (k === '-' || k === '_' || e.code === 'NumpadSubtract') { e.preventDefault(); step(-1); }
    else if (k === '0' || e.code === 'Numpad0') { e.preventDefault(); setZoom(1); }
  });

  // ---- Ctrl + lăn chuột ----
  let lastWheel = 0;
  window.addEventListener('wheel', (e) => {
    if (!e.ctrlKey) return;
    e.preventDefault();
    const now = Date.now();
    if (now - lastWheel < 140) return;
    lastWheel = now;
    step(e.deltaY < 0 ? 1 : -1);
  }, { passive: false });

  // ---- Nút trong menu Cài đặt ----
  document.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-zoom]');
    if (!btn) return;
    e.preventDefault();
    const action = btn.dataset.zoom;
    if (action === 'in') step(1);
    else if (action === 'out') step(-1);
    else setZoom(1);
  });

  document.addEventListener('DOMContentLoaded', updateControls);
  applyLocal();

  window.AppPrefs = {
    get: () => prefs,
    save,
    setZoom,
    zoom: () => zoom,
    // Hệ số cần chia khi tính tọa độ (chỉ khi dùng CSS zoom trên trình duyệt)
    cssZoom: () => (nativeZoom ? 1 : zoom),
  };
})();
