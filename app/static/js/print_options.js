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

  function saveServerOptions() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      try {
        await fetch(apiUrl, {
          method: 'POST',
          headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-CSRF-Token': csrfToken,
          },
          body: JSON.stringify(options),
        });
      } catch {
        // Local storage remains as a fallback if the server is temporarily unavailable.
      }
    }, 250);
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

  function restoreTextData() {
    if (!options.textData) return;
    const data = options.textData;

    // 1. Restore shop name
    if (data.shopName) {
      document.querySelectorAll('.invoice-header h1').forEach(el => {
        el.innerHTML = data.shopName;
      });
    }

    // 2. Restore contact lines (address, phone, email)
    document.querySelectorAll('.invoice-sheet').forEach(sheet => {
      const lines = sheet.querySelectorAll('.invoice-header .invoice-line');
      if (lines[0] && data.shopAddress) lines[0].innerHTML = data.shopAddress;
      if (lines[1] && data.shopPhone) lines[1].innerHTML = data.shopPhone;
      if (lines[2] && data.shopEmail) lines[2].innerHTML = data.shopEmail;
    });

    // 3. Restore payment details
    if (data.paymentDetails) {
      document.querySelectorAll('.invoice-payment-details, .payment-info').forEach(el => {
        el.innerHTML = data.paymentDetails;
      });
    }

    // 4. Restore footer text
    if (data.footer) {
      document.querySelectorAll('.invoice-footer, .invoice-footer-text').forEach(el => {
        el.innerHTML = data.footer;
      });
    }
  }

  function setupTemplateButtons() {
    const saveBtn = document.getElementById('save-template-btn');
    const resetBtn = document.getElementById('reset-template-btn');

    if (saveBtn) {
      saveBtn.addEventListener('click', () => {
        const textData = {};

        // Get Shop Name
        const shopNameEl = document.querySelector('.invoice-header h1');
        if (shopNameEl) textData.shopName = shopNameEl.innerHTML;

        // Get Shop Contact lines
        const lines = document.querySelectorAll('.invoice-header .invoice-line');
        if (lines[0]) textData.shopAddress = lines[0].innerHTML;
        if (lines[1]) textData.shopPhone = lines[1].innerHTML;
        if (lines[2]) textData.shopEmail = lines[2].innerHTML;

        // Get Payment Details
        const paymentEl = document.querySelector('.invoice-payment-details, .payment-info');
        if (paymentEl) textData.paymentDetails = paymentEl.innerHTML;

        // Get Footer Text
        const footerEl = document.querySelector('.invoice-footer, .invoice-footer-text');
        if (footerEl) textData.footer = footerEl.innerHTML;

        options.textData = textData;
        saveOptions(options);
        saveServerOptions();
        alert('Đã lưu thiết lập và nội dung mẫu thành công!');
      });
    }

    if (resetBtn) {
      resetBtn.addEventListener('click', async () => {
        if (confirm('Bạn có chắc chắn muốn khôi phục về mẫu mặc định ban đầu không?')) {
          localStorage.removeItem(storageKey);
          
          try {
            await fetch(apiUrl, {
              method: 'POST',
              headers: {
                Accept: 'application/json',
                'Content-Type': 'application/json',
                'X-CSRF-Token': csrfToken,
              },
              body: JSON.stringify(defaults),
            });
          } catch {
            // ignore
          }

          window.location.reload();
        }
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
      restoreTextData();
      setupEditableElements();
      setupDeleteButtons();
      setupAddRowButtons();
      setupTemplateButtons();
    });
})();
