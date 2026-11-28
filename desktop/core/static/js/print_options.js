(function () {
  const storageKey = 'minhAnhPrintOptions';
  const apiUrl = '/bills/print-options';
  const csrfToken = document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') || '';
  const defaults = {
    fontSize: 'normal',
    margin: 'normal',
    rowHeight: 'normal',
    imagePosition: 'payment',
    imageSize: 'medium',
    imageData: '',
    hidePayment: false,
    hideSignatures: false,
    hideFooter: false,
    colWidths: {},
  };

  const readOptions = () => {
    try {
      return { ...defaults, ...JSON.parse(localStorage.getItem(storageKey) || '{}') };
    } catch {
      return { ...defaults };
    }
  };

  const saveOptions = (options) => {
    try {
      localStorage.setItem(storageKey, JSON.stringify(options));
    } catch {
      localStorage.removeItem(storageKey);
    }
  };

  let options = readOptions();
  const body = document.body;
  const styleTag = document.createElement('style');
  document.head.appendChild(styleTag);
  let saveTimer = null;

  const classGroups = [
    'print-font-small', 'print-font-large', 'print-font-xlarge', 'print-font-xxlarge',
    'print-margin-normal', 'print-margin-tight', 'print-margin-wide',
    'print-row-compact', 'print-row-roomy',
    'print-image-small', 'print-image-large',
    'print-image-header', 'print-image-payment', 'print-image-footer',
    'print-hide-payment', 'print-hide-signatures', 'print-hide-footer',
  ];

  const pageMargins = {
    normal: '8mm',
    tight: '4mm',
    wide: '14mm',
  };

  async function fetchServerOptions() {
    const response = await fetch(apiUrl, {
      headers: { Accept: 'application/json' },
    });
    if (!response.ok) throw new Error('Không lấy được cấu hình in.');
    return response.json();
  }

  // Gửi thiết lập lên server. Trả về {ok, error}.
  async function postOptions(body) {
    try {
      const response = await fetch(apiUrl, {
        method: 'POST',
        headers: {
          Accept: 'application/json',
          'Content-Type': 'application/json',
          'X-CSRF-Token': csrfToken,
        },
        body: JSON.stringify(body),
      });
      const data = await response.json().catch(() => ({}));
      if (!response.ok) return { ok: false, error: data.error || 'Không lưu được thiết lập.' };
      return { ok: true };
    } catch {
      return { ok: false, error: 'Mất kết nối, chưa lưu được thiết lập.' };
    }
  }

  function setAutosaveStatus(state, text) {
    const el = document.getElementById('print-autosave');
    if (!el) return;
    el.className = `print-autosave is-${state}`;
    el.textContent = text;
  }

  // Tự lưu khi đổi tùy chọn (có trễ để gộp nhiều thay đổi)
  function saveServerOptions() {
    clearTimeout(saveTimer);
    setAutosaveStatus('saving', 'Đang lưu thay đổi...');
    saveTimer = setTimeout(async () => {
      const result = await postOptions(options);
      if (result.ok) {
        setAutosaveStatus('saved', '✓ Đã tự lưu');
      } else {
        setAutosaveStatus('error', result.error);
        window.UI?.toast(result.error, 'error');
      }
    }, 300);
  }

  function applyClasses() {
    body.classList.remove(...classGroups);
    body.classList.add(`print-margin-${options.margin}`);

    if (options.fontSize !== 'normal') body.classList.add(`print-font-${options.fontSize}`);
    if (options.rowHeight !== 'normal') body.classList.add(`print-row-${options.rowHeight}`);
    if (options.imageSize !== 'medium') body.classList.add(`print-image-${options.imageSize}`);
    if (options.imagePosition !== 'none') body.classList.add(`print-image-${options.imagePosition}`);
    if (options.hidePayment) body.classList.add('print-hide-payment');
    if (options.hideSignatures) body.classList.add('print-hide-signatures');
    if (options.hideFooter) body.classList.add('print-hide-footer');

    styleTag.textContent = `@page { size: A4; margin: ${pageMargins[options.margin] || pageMargins.normal}; }`;
  }

  function removeImages() {
    document.querySelectorAll('.print-image-holder').forEach((holder) => holder.remove());
  }

  function createImageHolder() {
    const holder = document.createElement('div');
    holder.className = 'print-image-holder';

    const image = document.createElement('img');
    image.className = 'print-custom-image';
    image.alt = 'Ảnh in tùy chỉnh';
    image.src = options.imageData;

    holder.appendChild(image);
    return holder;
  }

  function applyImage() {
    document.querySelectorAll('.qr-placeholder').forEach((qr) => {
      qr.classList.remove('has-image');
      const customImg = qr.querySelector('.print-custom-image');
      if (customImg) customImg.remove();
    });

    removeImages();
    if (!options.imageData || options.imagePosition === 'none') return;

    document.querySelectorAll('.invoice-sheet').forEach((sheet) => {
      const titleBlock = sheet.querySelector('.invoice-title-block') || sheet.querySelector('.header-right');
      const footer = sheet.querySelector('.invoice-footer') || sheet.querySelector('.invoice-footer-text');
      const qrPlaceholder = sheet.querySelector('.qr-placeholder');

      if (options.imagePosition === 'payment' && qrPlaceholder) {
        qrPlaceholder.classList.add('has-image');
        const img = document.createElement('img');
        img.className = 'print-custom-image';
        img.alt = 'QR Code';
        img.src = options.imageData;
        qrPlaceholder.appendChild(img);
      } else {
        const holder = createImageHolder();
        if (options.imagePosition === 'header' && titleBlock) {
          titleBlock.appendChild(holder);
        } else if (options.imagePosition === 'footer' && footer) {
          footer.insertAdjacentElement('beforebegin', holder);
        } else {
          sheet.appendChild(holder);
        }
      }
    });
  }

  function syncControls() {
    document.querySelectorAll('.print-option').forEach((control) => {
      control.value = options[control.dataset.printOption] || defaults[control.dataset.printOption];
    });

    document.querySelectorAll('.print-toggle').forEach((control) => {
      control.checked = Boolean(options[control.dataset.printToggle]);
    });

    const preview = document.querySelector('.print-image-preview');
    if (preview && options.imageData) {
      preview.src = options.imageData;
      preview.classList.add('active');
    } else if (preview) {
      preview.removeAttribute('src');
      preview.classList.remove('active');
    }
  }

  function applyAll({ persist = true } = {}) {
    applyClasses();
    applyImage();
    saveOptions(options);
    if (persist) saveServerOptions();
  }

  document.querySelectorAll('.print-option').forEach((control) => {
    control.addEventListener('change', () => {
      options[control.dataset.printOption] = control.value;
      applyAll();
    });
  });

  document.querySelectorAll('.print-toggle').forEach((control) => {
    control.addEventListener('change', () => {
      options[control.dataset.printToggle] = control.checked;
      applyAll();
    });
  });

  document.querySelector('.print-image-input')?.addEventListener('change', (event) => {
    const file = event.target.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.addEventListener('load', () => {
      options.imageData = String(reader.result || '');
      if (options.imagePosition === 'none') options.imagePosition = 'header';
      syncControls();
      applyAll();
    });
    reader.readAsDataURL(file);
  });

  document.querySelector('[data-print-remove-image]')?.addEventListener('click', () => {
    options.imageData = '';
    removeImages();
    applyAll();

    const preview = document.querySelector('.print-image-preview');
    if (preview) {
      preview.removeAttribute('src');
      preview.classList.remove('active');
    }
  });

  // --- Visual Editor Features ---
  function parseMoney(str) {
    return parseFloat(str.replace(/[^\d]/g, '')) || 0;
  }

  function formatMoney(num) {
    return new Intl.NumberFormat('vi-VN').format(num);
  }

  function updateCellMoney(cell, val) {
    if (!cell) return;
    const deleteBtn = cell.querySelector('.delete-row-btn');
    
    let valSpan = cell.querySelector('.cell-value');
    if (!valSpan) {
      valSpan = document.createElement('span');
      valSpan.className = 'cell-value';
    }
    valSpan.textContent = formatMoney(val);
    
    cell.textContent = '';
    cell.appendChild(valSpan);
    if (deleteBtn) cell.appendChild(deleteBtn);
  }

  function recalculateTotals(sheet) {
    if (!sheet) return;
    const tbody = sheet.querySelector('.invoice-table tbody');
    if (!tbody) return;
    const rows = tbody.querySelectorAll('tr');
    
    let subtotalSum = 0;
    let discountSum = 0;
    let totalSum = 0;
    
    const isSummarySheet = sheet.querySelector('.customer-summary-table') !== null;
    
    rows.forEach((row, index) => {
      // 1. Auto-update STT
      if (row.cells[0]) {
        row.cells[0].textContent = index + 1;
      }
      
      if (isSummarySheet) {
        if (row.cells.length >= 7) {
          const tamTinhVal = parseMoney(row.cells[4].textContent);
          const chietKhauVal = parseMoney(row.cells[5].textContent);
          const thanhToanVal = tamTinhVal - chietKhauVal;
          
          updateCellMoney(row.cells[6], thanhToanVal);
          
          subtotalSum += tamTinhVal;
          discountSum += chietKhauVal;
          totalSum += thanhToanVal;
        }
      } else {
        if (row.cells.length >= 6) {
          const qty = parseFloat(row.cells[2].textContent) || 0;
          const price = parseMoney(row.cells[4].textContent);
          const rowSubtotal = qty * price;
          
          updateCellMoney(row.cells[5], rowSubtotal);
          subtotalSum += rowSubtotal;
        }
      }
    });
    
    // 2. Update summary block
    const summaryDivs = sheet.querySelectorAll('.invoice-summary-table > div');
    for (let i = 0; i < summaryDivs.length; i++) {
      const text = summaryDivs[i].textContent.trim();
      if (text.includes('Cộng:') || text.includes('Tạm tính:')) {
        if (summaryDivs[i+1]) summaryDivs[i+1].textContent = formatMoney(subtotalSum);
      }
      if (text.includes('Chiết khấu:')) {
        if (summaryDivs[i+1]) {
          if (isSummarySheet) {
            summaryDivs[i+1].textContent = formatMoney(discountSum);
            totalSum = subtotalSum - discountSum;
          } else {
            const discText = summaryDivs[i+1].textContent;
            const match = discText.match(/\(([^)]+)%\)/);
            const percent = match ? parseFloat(match[1]) || 0 : 0;
            const discountAmount = subtotalSum * percent / 100;
            summaryDivs[i+1].innerHTML = formatMoney(discountAmount) + ` (${percent}%)`;
            totalSum = subtotalSum - discountAmount;
          }
        }
      }
      if (text.includes('TỔNG TIỀN THANH TOÁN:') || text.includes('Tổng thanh toán:')) {
        if (summaryDivs[i+1]) {
          const displayVal = isSummarySheet ? totalSum : (subtotalSum - (discountSum || (subtotalSum - totalSum)));
          summaryDivs[i+1].innerHTML = `<strong>${formatMoney(displayVal)}</strong>`;
          
          const summaryTotalBox = sheet.querySelector('.customer-summary-box div:last-child');
          if (summaryTotalBox && isSummarySheet) {
            summaryTotalBox.innerHTML = `<strong>Tổng thanh toán:</strong> ${formatMoney(totalSum)} đ`;
          }
        }
      }
    }
    updateAmountWords(sheet);
  }

  // "Bằng chữ": đọc tổng thanh toán thành chữ tiếng Việt (dùng hàm của money_input.js)
  function updateAmountWords(sheet) {
    const read = sheet?.querySelector('.invoice-read');
    // Đang gõ sửa tay dòng này thì không ghi đè (tránh nhảy con trỏ)
    if (!read || read.contains(document.activeElement)) return;
    if (typeof MoneyInput === 'undefined') return;
    const totals = sheet.querySelectorAll('.invoice-summary-table .total-row');
    const valueEl = totals[totals.length - 1];
    if (!valueEl) return;
    const total = parseMoney(valueEl.textContent);

    let words = read.querySelector('.amount-words');
    if (!words) {
      // Thay dòng chấm chấm, giữ nguyên nhãn "Bằng chữ:" (là phần của mẫu)
      const label = read.querySelector('strong');
      read.textContent = '';
      if (label) read.append(label, ' ');
      words = document.createElement('span');
      words.className = 'amount-words';
      read.append(words);
    }
    words.textContent = total > 0 ? `${MoneyInput.numberToVietnamese(total)} đồng.` : '';
  }

  function setupEditableElements() {
    document.querySelectorAll(
      '.invoice-header h1, ' +
      '.invoice-header .invoice-line, ' +
      '.invoice-title-block h2, ' +
      '.invoice-title-block div, ' +
      '.customer-summary-box div, ' +
      '.invoice-table th, ' +
      '.invoice-table td, ' +
      '.invoice-summary-table div, ' +
      '.invoice-read, ' +
      '.invoice-payment, ' +
      '.payment-info, ' +
      '.invoice-signatures strong, ' +
      '.invoice-signatures span, ' +
      '.invoice-signatures em, ' +
      '.header-right h2, ' +
      '.signature-title, .signature-sub, .signature-name, ' +
      '.invoice-footer, ' +
      '.invoice-footer-text'
    ).forEach(el => {
      if (el.classList.contains('delete-row-btn') || el.classList.contains('add-row-btn')) return;
      el.setAttribute('contenteditable', 'true');
      
      el.addEventListener('input', () => {
        const sheet = el.closest('.invoice-sheet');
        if (sheet) recalculateTotals(sheet);
      });
    });
  }

  function setupDeleteButtons() {
    document.querySelectorAll('.invoice-table tbody tr').forEach(row => {
      if (row.querySelector('.delete-row-btn')) return;
      if (row.cells.length < 2) return;
      
      const lastCell = row.cells[row.cells.length - 1];
      if (!lastCell) return;

      const btn = document.createElement('span');
      btn.className = 'delete-row-btn no-print';
      btn.innerHTML = '×';
      btn.title = 'Xóa dòng này';
      btn.addEventListener('click', (e) => {
        e.stopPropagation();
        const sheet = row.closest('.invoice-sheet');
        row.remove();
        recalculateTotals(sheet);
      });
      lastCell.appendChild(btn);
    });
  }

  function setupAddRowButtons() {
    document.querySelectorAll('.invoice-sheet').forEach(sheet => {
      const table = sheet.querySelector('.invoice-table');
      if (!table || sheet.querySelector('.add-row-btn')) return;
      
      const btn = document.createElement('button');
      btn.className = 'btn btn-secondary btn-sm no-print add-row-btn';
      btn.style.marginTop = '10px';
      btn.style.display = 'inline-flex';
      btn.style.alignItems = 'center';
      btn.style.gap = '4px';
      btn.innerHTML = '<span>+</span> Thêm dòng sản phẩm';
      btn.addEventListener('click', () => {
        const tbody = table.querySelector('tbody');
        if (!tbody) return;
        const lastRow = tbody.querySelector('tr');
        let newRow;
        
        if (lastRow) {
          newRow = lastRow.cloneNode(true);
          Array.from(newRow.cells).forEach((cell, idx) => {
            if (idx === 0) return;
            cell.textContent = '';
          });
          const oldBtn = newRow.querySelector('.delete-row-btn');
          if (oldBtn) oldBtn.remove();
        } else {
          newRow = document.createElement('tr');
          const colsCount = table.querySelectorAll('thead th').length || 6;
          for (let i = 0; i < colsCount; i++) {
            const cell = document.createElement('td');
            newRow.appendChild(cell);
          }
        }
        
        tbody.appendChild(newRow);
        setupDeleteButtons();
        setupEditableElements();
        recalculateTotals(sheet);
      });
      
      table.insertAdjacentElement('afterend', btn);
    });
  }

  // ---------------------------------------------------------------
  // Các phần thuộc MẪU (dùng chung cho mọi hóa đơn) — lưu theo khóa cố định.
  // Phần riêng từng hóa đơn (khách hàng, dòng sản phẩm, tổng tiền) KHÔNG lưu vào mẫu.
  // Tiêu đề và tên cột khác nhau giữa các loại trang nên lưu tách theo loại trang.
  // ---------------------------------------------------------------
  const pageKind = location.pathname.includes('/customer-summary') ? 'summary'
    : location.pathname.includes('/customer-invoices') ? 'invoices' : 'bill';
  const originalText = {};
  let templateDirty = false;

  function templateFields() {
    const fields = [];
    const add = (key, el) => { if (el) fields.push([key, el]); };
    document.querySelectorAll('.invoice-sheet').forEach((sheet) => {
      add('shopName', sheet.querySelector('.invoice-header h1'));
      const lines = sheet.querySelectorAll('.invoice-header .invoice-line');
      add('shopAddress', lines[0]);
      add('shopPhone', lines[1]);
      add('shopEmail', lines[2]);
      add(`${pageKind}.title`, sheet.querySelector('.header-right h2, .invoice-title-block h2'));
      sheet.querySelectorAll('.invoice-table thead th').forEach((th, i) => add(`${pageKind}.th.${i}`, th));
      add('readLabel', sheet.querySelector('.invoice-read strong'));
      add('paymentDetails', sheet.querySelector('.invoice-payment-details, .payment-info'));
      sheet.querySelectorAll('.signature-block').forEach((block, i) => {
        add(`sig.${i}.title`, block.querySelector('.signature-title'));
        add(`sig.${i}.sub`, block.querySelector('.signature-sub'));
        add(`sig.${i}.name`, block.querySelector('.signature-name'));
      });
      add('footer', sheet.querySelector('.invoice-footer, .invoice-footer-text'));
    });
    return fields;
  }

  // Ghi nhớ nội dung gốc (trước khi áp mẫu) để chỉ lưu phần đã thay đổi
  function captureOriginals() {
    templateFields().forEach(([key, el]) => {
      if (!(key in originalText)) originalText[key] = el.innerHTML.trim();
    });
  }

  function restoreTextData() {
    const data = options.textData || {};
    templateFields().forEach(([key, el]) => {
      if (typeof data[key] === 'string' && data[key] !== '') el.innerHTML = data[key];
    });
  }

  function collectTextData() {
    const data = {};
    templateFields().forEach(([key, el]) => {
      if (key in data) return; // nhiều tờ hóa đơn: lấy tờ đầu tiên
      const html = el.innerHTML.trim();
      if (html !== originalText[key]) data[key] = html;
    });
    return data;
  }

  function markTemplateFields() {
    templateFields().forEach(([key, el]) => {
      el.classList.add('tpl-field');
      el.dataset.tplKey = key;
      el.title = 'Phần của mẫu hóa đơn — sửa xong bấm "Lưu mẫu" (Ctrl+S) để dùng cho các lần in sau';
    });
    document.querySelectorAll('.invoice-sheet [contenteditable="true"]:not(.tpl-field)').forEach((el) => {
      if (!el.closest('.tpl-field')) el.title = 'Chỉ sửa tạm cho lần in này (không lưu vào mẫu)';
    });
  }

  function setTemplateDirty(dirty) {
    templateDirty = dirty;
    document.body.classList.toggle('tpl-dirty', dirty);
    if (dirty) setAutosaveStatus('dirty', '● Mẫu đã được sửa — bấm "Lưu mẫu" để giữ lại');
  }

  // Sửa phần mẫu ở một tờ -> đồng bộ sang các tờ khác + đánh dấu chưa lưu
  document.addEventListener('input', (e) => {
    const field = e.target.closest?.('.tpl-field');
    if (!field) return;
    const key = field.dataset.tplKey;
    document.querySelectorAll(`.tpl-field[data-tpl-key="${CSS.escape(key)}"]`).forEach((other) => {
      if (other !== field) other.innerHTML = field.innerHTML;
    });
    noteTemplateEdit();
  });

  function noteTemplateEdit() {
    if (templateDirty) return;
    setTemplateDirty(true);
    window.UI?.toast('Bạn đang sửa mẫu hóa đơn. Nhớ bấm "Lưu mẫu" (Ctrl+S) để lần sau vẫn giữ nguyên.', 'info', { duration: 4200 });
  }

  // ---------------------------------------------------------------
  // Kéo đổi độ rộng cột giống Excel: rê chuột vào đường kẻ giữa 2 tiêu đề cột rồi kéo.
  // Độ rộng lưu theo % bề rộng bảng (bảng luôn vừa khổ A4): cột này rộng ra thì cột bên phải hẹp lại.
  // Là một phần của MẪU -> lưu khi bấm "Lưu mẫu".
  // ---------------------------------------------------------------
  const RESIZE_ZONE = 5; // px hai bên đường kẻ cột
  const MIN_COL_PX = 24;

  const headerCells = (table) => Array.from(table.querySelectorAll('thead tr:first-child th'));

  function setColWidths(widths) {
    document.querySelectorAll('.invoice-table').forEach((table) => {
      const ths = headerCells(table);
      if (ths.length !== widths.length) return;
      ths.forEach((th, i) => { th.style.width = `${widths[i]}%`; });
    });
  }

  function applyColWidths() {
    const widths = (options.colWidths || {})[pageKind];
    if (Array.isArray(widths)) setColWidths(widths);
  }

  // Trả về chỉ số cột nằm bên trái đường kẻ dưới con trỏ, -1 nếu không ở gần đường kẻ nào
  function boundaryAt(table, clientX) {
    const ths = headerCells(table);
    for (let i = 0; i < ths.length - 1; i++) {
      if (Math.abs(clientX - ths[i].getBoundingClientRect().right) <= RESIZE_ZONE) return i;
    }
    return -1;
  }

  function setupColumnResize() {
    document.querySelectorAll('.invoice-table').forEach((table) => {
      const thead = table.tHead;
      if (!thead) return;

      thead.addEventListener('pointermove', (e) => {
        if (table.classList.contains('is-col-resizing')) return;
        table.classList.toggle('col-resize-hover', boundaryAt(table, e.clientX) >= 0);
      });
      thead.addEventListener('pointerleave', () => table.classList.remove('col-resize-hover'));
      // Không cho con trỏ gõ chữ nhảy vào ô tiêu đề khi bấm vào đường kẻ
      thead.addEventListener('mousedown', (e) => {
        if (boundaryAt(table, e.clientX) >= 0) e.preventDefault();
      });

      thead.addEventListener('pointerdown', (e) => {
        if (e.button !== 0) return;
        const idx = boundaryAt(table, e.clientX);
        if (idx < 0) return;
        e.preventDefault();

        const ths = headerCells(table);
        const tableWidth = table.getBoundingClientRect().width;
        const startPx = ths.map((th) => th.getBoundingClientRect().width);
        const pairPx = startPx[idx] + startPx[idx + 1];
        const toPct = (px) => Math.round((px / tableWidth) * 10000) / 100;
        const widths = startPx.map(toPct);
        const pairPct = widths[idx] + widths[idx + 1];
        const startX = e.clientX;

        table.classList.add('is-col-resizing');
        document.body.classList.add('col-resizing');
        thead.setPointerCapture?.(e.pointerId);

        const onMove = (ev) => {
          const leftPx = Math.min(Math.max(startPx[idx] + ev.clientX - startX, MIN_COL_PX), pairPx - MIN_COL_PX);
          widths[idx] = toPct(leftPx);
          widths[idx + 1] = Math.round((pairPct - widths[idx]) * 100) / 100;
          setColWidths(widths);
        };
        const onUp = (ev) => {
          thead.removeEventListener('pointermove', onMove);
          thead.removeEventListener('pointerup', onUp);
          thead.removeEventListener('pointercancel', onUp);
          thead.releasePointerCapture?.(ev.pointerId);
          table.classList.remove('is-col-resizing', 'col-resize-hover');
          document.body.classList.remove('col-resizing');
          if (ev.clientX === startX) return; // chỉ bấm, không kéo
          options.colWidths = { ...(options.colWidths || {}), [pageKind]: widths.slice() };
          saveOptions(options);
          noteTemplateEdit();
        };
        thead.addEventListener('pointermove', onMove);
        thead.addEventListener('pointerup', onUp);
        thead.addEventListener('pointercancel', onUp);
      });
    });
  }

  // Rời trang khi chưa lưu mẫu -> hỏi lại
  document.addEventListener('click', async (e) => {
    const link = e.target.closest('.print-actions a[href]');
    if (!link || !templateDirty) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const leave = window.UI
      ? await UI.confirm('Bạn đã sửa mẫu hóa đơn nhưng chưa lưu.\nRời trang sẽ mất các thay đổi này.', { okText: 'Rời trang', cancelText: 'Ở lại', danger: true, title: 'Chưa lưu mẫu' })
      : confirm('Bạn đã sửa mẫu hóa đơn nhưng chưa lưu. Rời trang?');
    if (leave) {
      templateDirty = false;
      window.location.href = link.href;
    }
  }, true);
  window.addEventListener('beforeunload', (e) => {
    if (templateDirty) { e.preventDefault(); e.returnValue = ''; }
  });

  function setupTemplateButtons() {
    const saveBtn = document.getElementById('save-template-btn');
    const resetBtn = document.getElementById('reset-template-btn');

    if (saveBtn) {
      saveBtn.addEventListener('click', () => {
        const textData = collectTextData();

        options.textData = textData;
        saveOptions(options);
        clearTimeout(saveTimer);

        const done = window.UI ? UI.busy(saveBtn, 'Đang lưu...') : () => {};
        const started = Date.now();
        postOptions(options).then(async (result) => {
          // Giữ hiệu ứng tối thiểu 450ms để người dùng cảm nhận được thao tác
          const wait = 450 - (Date.now() - started);
          if (wait > 0) await new Promise((r) => setTimeout(r, wait));
          if (result.ok) {
            setTemplateDirty(false);
            done('success', 'Đã lưu mẫu');
            setAutosaveStatus('saved', '✓ Đã lưu mẫu');
            window.UI?.toast('Đã lưu mẫu hóa đơn. Lần in sau sẽ dùng mẫu này.', 'success');
            document.querySelectorAll('.invoice-sheet').forEach((sheet) => window.UI?.pulse(sheet));
          } else {
            done('error');
            window.UI ? UI.toast(result.error, 'error') : alert(result.error);
          }
        });
      });

      // Ctrl+S để lưu mẫu nhanh
      document.addEventListener('keydown', (e) => {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
          e.preventDefault();
          if (!saveBtn.disabled) saveBtn.click();
        }
      });
    }

    if (resetBtn) {
      resetBtn.addEventListener('click', async () => {
        const ok = window.UI
          ? await UI.confirm('Khôi phục về mẫu mặc định?\nCác chỉnh sửa nội dung và ảnh QR đã lưu sẽ bị xóa.', { danger: true, okText: 'Khôi phục', title: 'Mẫu mặc định' })
          : confirm('Bạn có chắc chắn muốn khôi phục về mẫu mặc định ban đầu không?');
        if (!ok) return;
        const done = window.UI ? UI.busy(resetBtn, 'Đang khôi phục...') : () => {};
        localStorage.removeItem(storageKey);
        const result = await postOptions({ ...defaults, textData: {} });
        if (!result.ok) {
          done('error');
          window.UI?.toast(result.error, 'error');
          return;
        }
        setTemplateDirty(false);
        done('success', 'Đã khôi phục');
        window.UI?.toast('Đã khôi phục mẫu mặc định.', 'success');
        setTimeout(() => window.location.reload(), 700);
      });
    }
  }

  window.MINH_ANH_PRINT_OPTIONS_READY = fetchServerOptions()
    .then((serverOptions) => {
      options = { ...defaults, ...serverOptions };
      syncControls();
      applyAll({ persist: false });
    })
    .catch(() => {
      syncControls();
      applyAll({ persist: false });
    })
    .finally(() => {
      captureOriginals();
      restoreTextData();
      document.querySelectorAll('.invoice-sheet').forEach(updateAmountWords);
      applyColWidths();
      setupColumnResize();
      setupEditableElements();
      markTemplateFields();
      setupDeleteButtons();
      setupAddRowButtons();
      setupTemplateButtons();
    });
})();
