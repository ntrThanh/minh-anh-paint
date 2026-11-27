/* Bố cục trang Tổng quan: sắp xếp, đổi độ rộng, ẩn/hiện, đổi tên các ô.
 * Bố cục lưu ở server (AppPrefs.save({dashboard})) — giữ nguyên giữa các lần mở app.
 * Chạy ngay khi lưới vừa được dựng (trước khi trang hiện ra) để không bị nháy bố cục cũ.
 */
(function () {
  const grid = document.getElementById('dash_grid');
  if (!grid) return;

  const SIZES = [3, 4, 6, 8, 12];
  const SIZE_LABEL = { 3: '1/4', 4: '1/3', 6: '1/2', 8: '2/3', 12: 'Cả hàng' };
  const reduceMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
  const widgets = [...grid.querySelectorAll('.dash-widget')];
  const byId = new Map(widgets.map((w) => [w.dataset.widget, w]));
  const defaultOrder = widgets.map((w) => w.dataset.widget);
  const titleOf = (w) => w.querySelector('[data-title]');
  const defaultTitles = new Map(widgets.map((w) => [w.dataset.widget, titleOf(w)?.textContent.trim() || '']));

  const saved = (window.APP_PREFS && window.APP_PREFS.dashboard) || {};
  let layout = {
    order: Array.isArray(saved.order) ? saved.order : [],
    hidden: Array.isArray(saved.hidden) ? saved.hidden : [],
    sizes: saved.sizes || {},
    titles: saved.titles || {},
  };

  const sizeOf = (w) => Number(layout.sizes[w.dataset.widget]) || Number(w.dataset.defaultSize) || 4;

  // ---------------------------------------------------------------- Áp dụng bố cục
  function apply() {
    const order = [
      ...layout.order.filter((id) => byId.has(id)),
      ...defaultOrder.filter((id) => !layout.order.includes(id)),
    ];
    order.forEach((id) => grid.appendChild(byId.get(id)));
    widgets.forEach((w) => {
      const id = w.dataset.widget;
      w.style.gridColumn = `span ${sizeOf(w)}`;
      w.hidden = layout.hidden.includes(id);
      const t = titleOf(w);
      if (t) t.textContent = layout.titles[id] || defaultTitles.get(id);
      const sizeBtn = w.querySelector('.dash-size-label');
      if (sizeBtn) sizeBtn.textContent = SIZE_LABEL[sizeOf(w)];
    });
    renderTray();
  }

  function currentOrder() {
    return [...grid.querySelectorAll('.dash-widget')].map((w) => w.dataset.widget);
  }

  let saveTimer = null;
  function persist() {
    layout.order = currentOrder();
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => window.AppPrefs?.save({ dashboard: layout }), 250);
  }

  // ---------------------------------------------------------------- Hiệu ứng trượt (FLIP)
  function flip(mutate) {
    const items = [...grid.children].filter((el) => !el.classList.contains('dragging'));
    const first = new Map(items.map((el) => [el, el.getBoundingClientRect()]));
    mutate();
    if (reduceMotion) return;
    const z = window.AppPrefs?.cssZoom() || 1;
    items.forEach((el) => {
      if (!el.isConnected) return;
      const a = first.get(el);
      const b = el.getBoundingClientRect();
      const dx = (a.left - b.left) / z;
      const dy = (a.top - b.top) / z;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
      el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], {
        duration: 220,
        easing: 'cubic-bezier(.2, .8, .2, 1)',
      });
    });
  }

  // ---------------------------------------------------------------- Ô đang ẩn
  const tray = document.getElementById('dash_hidden_tray');
  function renderTray() {
    if (!tray) return;
    tray.innerHTML = '';
    const hidden = widgets.filter((w) => w.hidden);
    if (!hidden.length) return;
    const label = document.createElement('span');
    label.className = 'dash-tray-label';
    label.textContent = 'Đang ẩn:';
    tray.appendChild(label);
    hidden.forEach((w) => {
      const chip = document.createElement('button');
      chip.type = 'button';
      chip.className = 'dash-chip';
      chip.title = 'Hiện lại ô này';
      chip.textContent = `＋ ${titleOf(w)?.textContent.trim() || w.dataset.widget}`;
      chip.addEventListener('click', () => {
        layout.hidden = layout.hidden.filter((id) => id !== w.dataset.widget);
        flip(() => { w.hidden = false; });
        w.classList.add('dash-appear');
        setTimeout(() => w.classList.remove('dash-appear'), 400);
        renderTray();
        persist();
      });
      tray.appendChild(chip);
    });
  }

  apply();

  // ================================================================ Chế độ chỉnh sửa
  const editBtn = document.getElementById('dash_edit_btn');
  const resetBtn = document.getElementById('dash_reset_btn');
  const toolbar = document.getElementById('dash_toolbar');
  let editing = false;

  function addControls(w) {
    const handle = document.createElement('button');
    handle.type = 'button';
    handle.className = 'dash-handle';
    handle.textContent = '⠿';
    handle.title = 'Kéo để di chuyển (hoặc dùng phím mũi tên)';
    handle.setAttribute('aria-label', `Di chuyển ô ${titleOf(w)?.textContent.trim() || ''}`);

    const controls = document.createElement('div');
    controls.className = 'dash-controls';
    controls.innerHTML =
      '<button type="button" class="dash-ctl" data-act="shrink" title="Hẹp lại">⇤</button>' +
      `<span class="dash-size-label" title="Độ rộng hiện tại">${SIZE_LABEL[sizeOf(w)]}</span>` +
      '<button type="button" class="dash-ctl" data-act="grow" title="Rộng ra">⇥</button>' +
      '<button type="button" class="dash-ctl dash-ctl-hide" data-act="hide" title="Ẩn ô này">✕</button>';

    w.prepend(handle);
    w.appendChild(controls);

    controls.addEventListener('click', (e) => {
      const act = e.target.closest('[data-act]')?.dataset.act;
      if (!act) return;
      const id = w.dataset.widget;
      if (act === 'hide') {
        flip(() => { w.hidden = true; });
        layout.hidden = [...new Set([...layout.hidden, id])];
        renderTray();
        persist();
        window.UI?.toast(`Đã ẩn "${titleOf(w)?.textContent.trim()}". Bấm vào ô ở thanh trên để hiện lại.`, 'info');
        return;
      }
      const idx = SIZES.indexOf(sizeOf(w));
      const next = SIZES[Math.max(0, Math.min(SIZES.length - 1, idx + (act === 'grow' ? 1 : -1)))];
      if (next === sizeOf(w)) { window.UI?.pulse(w); return; }
      layout.sizes = { ...layout.sizes, [id]: next };
      flip(() => { w.style.gridColumn = `span ${next}`; });
      controls.querySelector('.dash-size-label').textContent = SIZE_LABEL[next];
      persist();
    });

    // Bàn phím: mũi tên trên tay cầm để di chuyển
    handle.addEventListener('keydown', (e) => {
      const back = e.key === 'ArrowLeft' || e.key === 'ArrowUp';
      const fwd = e.key === 'ArrowRight' || e.key === 'ArrowDown';
      if (!back && !fwd) return;
      e.preventDefault();
      const visible = (el) => el && !el.hidden;
      let sib = back ? w.previousElementSibling : w.nextElementSibling;
      while (sib && !visible(sib)) sib = back ? sib.previousElementSibling : sib.nextElementSibling;
      if (!sib) return;
      flip(() => (back ? sib.before(w) : sib.after(w)));
      handle.focus();
      persist();
    });

    // Đổi tên ô
    const t = titleOf(w);
    if (t) {
      t.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') { e.preventDefault(); t.blur(); }
        if (e.key === 'Escape') { t.textContent = layout.titles[w.dataset.widget] || defaultTitles.get(w.dataset.widget); t.blur(); }
      });
      t.addEventListener('blur', () => {
        if (!editing) return;
        const id = w.dataset.widget;
        const text = t.textContent.replace(/\s+/g, ' ').trim().slice(0, 80);
        const titles = { ...layout.titles };
        if (!text || text === defaultTitles.get(id)) {
          delete titles[id];
          t.textContent = defaultTitles.get(id);
        } else {
          titles[id] = text;
          t.textContent = text;
        }
        if (JSON.stringify(titles) !== JSON.stringify(layout.titles)) {
          layout.titles = titles;
          renderTray();
          persist();
        }
      });
    }
  }

  function setEditing(on) {
    editing = on;
    grid.classList.toggle('editing', on);
    toolbar?.classList.toggle('editing', on);
    editBtn.setAttribute('aria-pressed', String(on));
    editBtn.textContent = on ? '✓ Xong' : '✎ Tùy chỉnh bố cục';
    editBtn.classList.toggle('btn-primary', on);
    editBtn.classList.toggle('btn-secondary', !on);
    widgets.forEach((w) => {
      if (on && !w.querySelector('.dash-handle')) addControls(w);
      const t = titleOf(w);
      if (t) {
        if (on) t.setAttribute('contenteditable', 'true');
        else t.removeAttribute('contenteditable');
      }
    });
    if (!on) {
      clearTimeout(saveTimer);
      window.AppPrefs?.save({ dashboard: { ...layout, order: currentOrder() } }).then((r) => {
        if (r) window.UI?.toast('Đã lưu bố cục trang Tổng quan.', 'success');
      });
    }
  }

  // ---------------------------------------------------------------- Kéo-thả bằng con trỏ
  let drag = null;
  const DRAG_THRESHOLD = 6;

  function onPointerDown(e) {
    if (!editing || e.button !== 0) return;
    const w = e.target.closest('.dash-widget');
    if (!w || e.target.closest('.dash-controls, [contenteditable="true"], a, input, select, textarea')) return;
    const fromHandle = !!e.target.closest('.dash-handle');
    drag = { w, startX: e.clientX, startY: e.clientY, started: false, fromHandle, pointerId: e.pointerId };
    if (fromHandle) e.preventDefault();
    window.addEventListener('pointermove', onPointerMove);
    window.addEventListener('pointerup', onPointerUp);
    window.addEventListener('pointercancel', onPointerCancel);
  }

  function begin(e) {
    const { w } = drag;
    const z = window.AppPrefs?.cssZoom() || 1;
    const r = w.getBoundingClientRect();
    const ph = document.createElement('div');
    ph.className = 'dash-placeholder';
    ph.style.gridColumn = w.style.gridColumn;
    ph.style.height = `${r.height / z}px`;
    w.before(ph);
    drag.ph = ph;
    drag.origIndex = [...grid.children].indexOf(ph);
    drag.offX = (drag.startX - r.left) / z;
    drag.offY = (drag.startY - r.top) / z;
    Object.assign(w.style, {
      width: `${r.width / z}px`,
      height: `${r.height / z}px`,
      left: `${r.left / z}px`,
      top: `${r.top / z}px`,
    });
    w.classList.add('dragging');
    document.body.classList.add('dash-dragging');
    drag.started = true;
    moveTo(e);
  }

  function moveTo(e) {
    const z = window.AppPrefs?.cssZoom() || 1;
    drag.w.style.left = `${e.clientX / z - drag.offX}px`;
    drag.w.style.top = `${e.clientY / z - drag.offY}px`;

    // Tự cuộn khi kéo gần mép trên/dưới
    const edge = 70;
    if (e.clientY < edge) window.scrollBy(0, -14);
    else if (e.clientY > window.innerHeight - edge) window.scrollBy(0, 14);

    const under = document.elementFromPoint(e.clientX, e.clientY);
    const target = under?.closest('.dash-widget');
    if (!target || target === drag.w || target.hidden || !grid.contains(target)) return;
    const tr = target.getBoundingClientRect();
    const gridWidth = grid.getBoundingClientRect().width;
    const vertical = tr.width > gridWidth * 0.7; // ô rộng: chèn trên/dưới; ô hẹp: chèn trái/phải
    const before = vertical ? e.clientY < tr.top + tr.height / 2 : e.clientX < tr.left + tr.width / 2;
    if (before && target.previousElementSibling === drag.ph) return;
    if (!before && target.nextElementSibling === drag.ph) return;
    flip(() => grid.insertBefore(drag.ph, before ? target : target.nextSibling));
  }

  function onPointerMove(e) {
    if (!drag) return;
    if (!drag.started) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < DRAG_THRESHOLD) return;
      begin(e);
      return;
    }
    e.preventDefault();
    moveTo(e);
  }

  function finish(cancel) {
    window.removeEventListener('pointermove', onPointerMove);
    window.removeEventListener('pointerup', onPointerUp);
    window.removeEventListener('pointercancel', onPointerCancel);
    if (!drag) return;
    const { w, ph, started, origIndex } = drag;
    drag = null;
    if (!started) return;
    if (cancel) {
      const ref = [...grid.children].filter((el) => el !== ph && el !== w)[origIndex] || null;
      grid.insertBefore(ph, ref);
    }
    const from = w.getBoundingClientRect();
    const before = currentOrder().join();
    ph.replaceWith(w);
    w.classList.remove('dragging');
    document.body.classList.remove('dash-dragging');
    ['width', 'height', 'left', 'top'].forEach((p) => { w.style[p] = ''; });
    if (!reduceMotion) {
      const z = window.AppPrefs?.cssZoom() || 1;
      const to = w.getBoundingClientRect();
      w.animate(
        [
          { transform: `translate(${(from.left - to.left) / z}px, ${(from.top - to.top) / z}px) scale(1.02)` },
          { transform: 'none' },
        ],
        { duration: 240, easing: 'cubic-bezier(.2, .9, .2, 1.1)' },
      );
    }
    if (!cancel) persist();
    else if (before !== currentOrder().join()) persist();
  }

  const onPointerUp = () => finish(false);
  const onPointerCancel = () => finish(true);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && drag?.started) { e.preventDefault(); finish(true); }
  });
  grid.addEventListener('pointerdown', onPointerDown);
  // Chặn bấm link trong ô khi đang chỉnh sửa
  grid.addEventListener('click', (e) => {
    if (editing && e.target.closest('a')) e.preventDefault();
  }, true);

  // ---------------------------------------------------------------- Nút
  editBtn?.addEventListener('click', () => setEditing(!editing));
  resetBtn?.addEventListener('click', async () => {
    const ok = window.UI
      ? await UI.confirm('Đưa trang Tổng quan về bố cục mặc định?\nThứ tự, độ rộng, tên và các ô đã ẩn sẽ được đặt lại.', { okText: 'Khôi phục', title: 'Bố cục mặc định' })
      : confirm('Đưa trang Tổng quan về bố cục mặc định?');
    if (!ok) return;
    layout = { order: [], hidden: [], sizes: {}, titles: {} };
    flip(apply);
    widgets.forEach((w) => {
      const label = w.querySelector('.dash-size-label');
      if (label) label.textContent = SIZE_LABEL[sizeOf(w)];
    });
    persist();
    window.UI?.toast('Đã khôi phục bố cục mặc định.', 'success');
  });

  window.DashboardLayout = { get: () => ({ ...layout, order: currentOrder() }), setEditing };
})();
