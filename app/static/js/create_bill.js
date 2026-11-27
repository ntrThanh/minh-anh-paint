const searchInput = document.getElementById('product_search');
const searchResult = document.getElementById('search_result');
const billItemsBody = document.getElementById('bill_items');
const billTotal = document.getElementById('bill_total');
const billTotalTop = document.getElementById('bill_total_top');
const saveBillBtn = document.getElementById('save_bill_btn');
const printBillBtn = document.getElementById('print_bill_btn');
const discountPercentInput = document.getElementById('discount_percent');
const subtotalAmount = document.getElementById('subtotal_amount');
const discountAmount = document.getElementById('discount_amount');
const payableAmount = document.getElementById('payable_amount');
const cancelBillBtn = document.getElementById('cancel_bill_btn');
const cancelBillModal = document.getElementById('cancel_bill_modal');
const closeCancelBillModal = document.getElementById('close_cancel_bill_modal');
const keepBillBtn = document.getElementById('keep_bill_btn');
const confirmClearBillBtn = document.getElementById('confirm_clear_bill_btn');
const DRAFT_KEY = 'minh_anh_create_bill_draft';
const billItems = [];
let draftPersistenceEnabled = true;

function formatMoney(value) {
  return Number(value || 0).toLocaleString('vi-VN') + ' đ';
}

function formatDateTimeLocal(date) {
  const pad = value => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function setDefaultSaleDate() {
  const saleDate = document.getElementById('sale_date');
  if (saleDate && !saleDate.value) {
    saleDate.value = formatDateTimeLocal(new Date());
  }
}

function getDiscountPercent() {
  return Math.min(100, Math.max(0, Number(discountPercentInput?.value || 0)));
}

function getDraftPayload() {
  return {
    buyer_name: document.getElementById('buyer_name').value,
    buyer_phone: document.getElementById('buyer_phone').value,
    buyer_address: document.getElementById('buyer_address')?.value || '',
    seller_name: document.getElementById('seller_name').value,
    sale_date: document.getElementById('sale_date').value,
    discount_percent: getDiscountPercent(),
    items: billItems,
    saved_at: new Date().toISOString()
  };
}

function saveDraft() {
  if (!draftPersistenceEnabled) {
    return;
  }
  localStorage.setItem(DRAFT_KEY, JSON.stringify(getDraftPayload()));
}

function clearDraft() {
  localStorage.removeItem(DRAFT_KEY);
}

function openCancelBillModal() {
  if (cancelBillModal) {
    cancelBillModal.hidden = false;
    confirmClearBillBtn?.focus();
  }
}

function closeCancelBillConfirm() {
  if (cancelBillModal) {
    cancelBillModal.hidden = true;
  }
}

function clearCurrentBill() {
  draftPersistenceEnabled = false;
  clearDraft();

  document.getElementById('buyer_name').value = '';
  document.getElementById('buyer_phone').value = '';
  if (document.getElementById('buyer_address')) document.getElementById('buyer_address').value = '';
  document.getElementById('seller_name').value = 'Sơn Minh Anh';
  document.getElementById('sale_date').value = '';
  discountPercentInput.value = 0;
  searchInput.value = '';
  searchResult.innerHTML = '<div class="product-grid-empty">Nhập tên/mã sản phẩm hoặc bấm vào ô tìm kiếm để chọn.</div>';
  billItems.splice(0, billItems.length);

  setDefaultSaleDate();
  renderBillItems();
  closeCancelBillConfirm();
  draftPersistenceEnabled = true;
  saveDraft();
  document.getElementById('buyer_name').focus();
}

function loadDraft() {
  if (window.REUSE_BILL_DATA) {
    return false;
  }

  const rawDraft = localStorage.getItem(DRAFT_KEY);
  if (!rawDraft) {
    return false;
  }

  try {
    const draft = JSON.parse(rawDraft);
    document.getElementById('buyer_name').value = draft.buyer_name || '';
    document.getElementById('buyer_phone').value = draft.buyer_phone || '';
    if (document.getElementById('buyer_address')) document.getElementById('buyer_address').value = draft.buyer_address || '';
    document.getElementById('seller_name').value = draft.seller_name || 'Sơn Minh Anh';
    const saleDateInput = document.getElementById('sale_date');
    saleDateInput.value = draft.sale_date || saleDateInput.value;
    discountPercentInput.value = draft.discount_percent || 0;

    billItems.splice(0, billItems.length);
    (draft.items || []).forEach(item => {
      billItems.push({
        product_id: item.product_id,
        product_code: item.product_code,
        product_name: item.product_name,
        product_unit: item.product_unit || '',
        stock: item.stock,
        quantity: Number(item.quantity || 1),
        unit_price: Number(item.unit_price || 0),
        subtotal: Number(item.subtotal || 0)
      });
    });
    return true;
  } catch (_error) {
    clearDraft();
    return false;
  }
}

function renderBillItems() {
  billItemsBody.innerHTML = '';
  let subtotal = 0;

  if (billItems.length === 0) {
    billItemsBody.innerHTML = '<tr><td colspan="7" class="center muted bill-empty-row">Chưa có sản phẩm nào trong hóa đơn.</td></tr>';
  }

  billItems.forEach((item, index) => {
    item.quantity = Math.max(1, Number(item.quantity || 1));
    item.unit_price = Math.max(0, Number(item.unit_price || 0));
    item.subtotal = item.quantity * item.unit_price;
    subtotal += item.subtotal;

    const formattedPrice = typeof MoneyInput !== 'undefined' ? MoneyInput.formatNumber(item.unit_price) : item.unit_price;

    const tr = document.createElement('tr');
    tr.innerHTML = `
      <td class="center">${index + 1}</td>
      <td>${item.product_code}</td>
      <td>
        <div class="line-product-name">${item.product_name}</div>
        <div class="line-product-meta">Tồn kho: ${item.stock ?? '-'}${item.product_unit ? ' | ĐVT: ' + item.product_unit : ''}</div>
      </td>
      <td><input type="number" min="1" value="${item.quantity}" data-index="${index}" data-field="quantity" class="form-input line-input"></td>
      <td><input type="text" inputmode="numeric" value="${formattedPrice}" data-index="${index}" data-field="unit_price" class="form-input line-input line-price-input"></td>
      <td class="line-subtotal">${formatMoney(item.subtotal)}</td>
      <td><button type="button" class="btn btn-sm btn-danger remove-item" data-index="${index}">Xóa</button></td>
    `;
    billItemsBody.appendChild(tr);
  });

  const discountPercent = getDiscountPercent();
  const discountValue = subtotal * discountPercent / 100;
  const total = Math.max(0, subtotal - discountValue);
  const totalText = 'Tổng: ' + formatMoney(total);
  billTotal.textContent = totalText;
  billTotalTop.textContent = totalText;
  subtotalAmount.textContent = formatMoney(subtotal);
  discountAmount.textContent = `${formatMoney(discountValue)} (${discountPercent}%)`;
  payableAmount.textContent = formatMoney(total);

  document.querySelectorAll('.line-input').forEach(input => {
    input.addEventListener('change', e => {
      const idx = Number(e.target.dataset.index);
      const field = e.target.dataset.field;
      if (field === 'unit_price') {
        billItems[idx][field] = typeof MoneyInput !== 'undefined' ? MoneyInput.parseNumber(e.target.value) : Number(e.target.value || 0);
      } else {
        billItems[idx][field] = Number(e.target.value || 0);
      }
      renderBillItems();
      saveDraft();
    });
  });

  // Format price inputs with comma separators
  document.querySelectorAll('.line-price-input').forEach(input => {
    input.addEventListener('input', e => {
      if (typeof MoneyInput !== 'undefined') {
        const rawVal = e.target.value;
        const cursorPos = e.target.selectionStart;

        // Đếm số ký tự số trước con trỏ
        let digitsBeforeCursor = 0;
        for (let i = 0; i < cursorPos; i++) {
          if (/\d/.test(rawVal[i])) {
            digitsBeforeCursor++;
          }
        }

        const raw = MoneyInput.parseNumber(rawVal);
        const formatted = raw > 0 ? MoneyInput.formatNumber(raw) : '';
        e.target.value = formatted;

        // Tính toán vị trí con trỏ mới dựa trên số ký tự số đã đếm
        let newCursorPos = 0;
        let digitCount = 0;
        while (digitCount < digitsBeforeCursor && newCursorPos < formatted.length) {
          if (/\d/.test(formatted[newCursorPos])) {
            digitCount++;
          }
          newCursorPos++;
        }

        e.target.setSelectionRange(newCursorPos, newCursorPos);
      }
    });
    input.addEventListener('keydown', e => {
      if ([8, 9, 13, 27, 37, 38, 39, 40, 46].includes(e.keyCode)) return;
      if ((e.ctrlKey || e.metaKey) && [65, 67, 86, 88].includes(e.keyCode)) return;
      if (!/^\d$/.test(e.key)) e.preventDefault();
    });
  });

  document.querySelectorAll('.remove-item').forEach(btn => {
    btn.addEventListener('click', e => {
      const idx = Number(e.target.dataset.index);
      billItems.splice(idx, 1);
      renderBillItems();
      saveDraft();
    });
  });
}

function addProduct(product) {
  const existed = billItems.find(item => item.product_id === product.id);
  if (existed) {
    existed.quantity += 1;
  } else {
    billItems.push({
      product_id: product.id,
      product_code: product.code,
      product_name: product.name,
      product_unit: product.unit || '',
      stock: product.stock,
      quantity: 1,
      unit_price: Number(product.unit_price),
      subtotal: Number(product.unit_price)
    });
  }
  renderBillItems();
  saveDraft();
}

function loadReuseBillData() {
  const data = window.REUSE_BILL_DATA;
  if (!data) {
    return;
  }

  document.getElementById('buyer_name').value = data.buyer_name || '';
  document.getElementById('buyer_phone').value = data.buyer_phone || '';
  if (document.getElementById('buyer_address')) document.getElementById('buyer_address').value = data.buyer_address || '';
  document.getElementById('seller_name').value = data.seller_name || 'Sơn Minh Anh';
  discountPercentInput.value = data.discount_percent || 0;

  billItems.splice(0, billItems.length);
  (data.items || []).forEach(item => {
    billItems.push({
      product_id: item.product_id,
      product_code: item.product_code,
      product_name: item.product_name,
      product_unit: item.product_unit || '',
      stock: item.stock,
      quantity: Number(item.quantity || 1),
      unit_price: Number(item.unit_price || 0),
      subtotal: Number(item.subtotal || 0)
    });
  });
  saveDraft();
}

async function loadProducts(keyword = '') {
  const response = await fetch(`/products/api/search?q=${encodeURIComponent(keyword)}`);
  const data = await response.json();

  if (data.length === 0) {
    searchResult.innerHTML = '<div class="product-grid-empty">Không tìm thấy sản phẩm.</div>';
    return;
  }

  searchResult.innerHTML = data.map((item, index) => `
    <article class="product-choice">
      <div class="product-choice-code">${item.code}</div>
      <div class="product-choice-name">${item.name}</div>
      <div class="product-choice-meta">
        <span>Tồn kho</span>
        <strong>${item.stock}</strong>
      </div>
      <div class="product-choice-meta">
        <span>Đơn giá</span>
        <strong>${formatMoney(item.unit_price)}</strong>
      </div>
      <button type="button" class="btn btn-sm btn-primary choose-product" data-index="${index}">Chọn</button>
    </article>
  `).join('');

  document.querySelectorAll('.choose-product').forEach(button => {
    button.addEventListener('click', () => {
      addProduct(data[Number(button.dataset.index)]);
      searchInput.value = '';
      searchInput.focus();
    });
  });
}

let debounceTimer = null;
searchInput?.addEventListener('input', () => {
  clearTimeout(debounceTimer);
  debounceTimer = setTimeout(() => loadProducts(searchInput.value.trim()), 200);
});

searchInput?.addEventListener('focus', () => {
  loadProducts(searchInput.value.trim());
});

discountPercentInput?.addEventListener('input', () => {
  const discountPercent = getDiscountPercent();
  if (Number(discountPercentInput.value) !== discountPercent) {
    discountPercentInput.value = discountPercent;
  }
  renderBillItems();
  saveDraft();
});

['buyer_name', 'buyer_phone', 'buyer_address', 'seller_name', 'sale_date'].forEach(id => {
  document.getElementById(id)?.addEventListener('input', saveDraft);
});

cancelBillBtn?.addEventListener('click', openCancelBillModal);
closeCancelBillModal?.addEventListener('click', closeCancelBillConfirm);
keepBillBtn?.addEventListener('click', closeCancelBillConfirm);
cancelBillModal?.addEventListener('click', event => {
  if (event.target === cancelBillModal) {
    closeCancelBillConfirm();
  }
});
confirmClearBillBtn?.addEventListener('click', clearCurrentBill);

document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && cancelBillModal && !cancelBillModal.hidden) {
    closeCancelBillConfirm();
  }
});

window.addEventListener('pagehide', saveDraft);

async function submitBill({ printAfterSave = false } = {}) {
  setDefaultSaleDate();

  const payload = {
    buyer_name: document.getElementById('buyer_name').value.trim(),
    buyer_phone: document.getElementById('buyer_phone').value.trim(),
    buyer_address: (document.getElementById('buyer_address')?.value || '').trim(),
    seller_name: document.getElementById('seller_name').value.trim(),
    sale_date: document.getElementById('sale_date').value,
    discount_percent: getDiscountPercent(),
    items: billItems
  };

  if (!payload.buyer_name) {
    alert('Vui lòng nhập tên người mua.');
    document.getElementById('buyer_name').focus();
    return;
  }
  if (billItems.length === 0) {
    alert('Vui lòng chọn ít nhất một sản phẩm.');
    searchInput.focus();
    return;
  }

  const response = await fetch('/bills/create', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'X-CSRF-Token': window.APP_CSRF_TOKEN
    },
    body: JSON.stringify(payload)
  });
  const result = await response.json();

  if (!response.ok) {
    alert(result.error || 'Không thể lưu hóa đơn.');
    return;
  }

  draftPersistenceEnabled = false;
  clearDraft();
  window.location = printAfterSave ? `/bills/${result.bill_id}/print?autoprint=1` : `/bills/${result.bill_id}`;
}

saveBillBtn?.addEventListener('click', () => submitBill());
printBillBtn?.addEventListener('click', () => submitBill({ printAfterSave: true }));

setDefaultSaleDate();
if (!loadDraft()) {
  loadReuseBillData();
}
renderBillItems();
loadProducts();
