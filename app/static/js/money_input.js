/**
 * money_input.js
 * Auto-format số tiền với dấu phẩy ngăn cách hàng nghìn
 * và hiển thị bằng chữ tiếng Việt phía dưới.
 */

const MoneyInput = (() => {

  // ── Đọc số tiền bằng chữ tiếng Việt ─────────────────────────

  const DIGITS = ['không', 'một', 'hai', 'ba', 'bốn', 'năm', 'sáu', 'bảy', 'tám', 'chín'];

  function readGroup(hundreds, tens, units, showZeroHundreds) {
    const parts = [];

    if (hundreds > 0) {
      parts.push(DIGITS[hundreds] + ' trăm');
      if (tens === 0 && units > 0) {
        parts.push('lẻ');
      }
    } else if (showZeroHundreds) {
      parts.push('không trăm');
      if (tens === 0 && units > 0) {
        parts.push('lẻ');
      }
    }

    if (tens > 1) {
      parts.push(DIGITS[tens] + ' mươi');
      if (units === 1) {
        parts.push('mốt');
      } else if (units === 4) {
        parts.push('tư');
      } else if (units === 5) {
        parts.push('lăm');
      } else if (units > 0) {
        parts.push(DIGITS[units]);
      }
    } else if (tens === 1) {
      parts.push('mười');
      if (units === 5) {
        parts.push('lăm');
      } else if (units > 0) {
        parts.push(DIGITS[units]);
      }
    } else if (units > 0) {
      parts.push(DIGITS[units]);
    }

    return parts.join(' ');
  }

  function numberToVietnamese(num) {
    if (num === 0) return 'Không';
    if (num < 0) return 'Âm ' + numberToVietnamese(-num).toLowerCase();

    // Truncate decimals
    num = Math.floor(num);

    const SCALE = ['', ' nghìn', ' triệu', ' tỷ', ' nghìn tỷ', ' triệu tỷ'];
    const groups = [];

    while (num > 0) {
      groups.push(num % 1000);
      num = Math.floor(num / 1000);
    }

    const textParts = [];
    for (let i = groups.length - 1; i >= 0; i--) {
      const g = groups[i];
      if (g === 0) continue;

      const hundreds = Math.floor(g / 100);
      const tens = Math.floor((g % 100) / 10);
      const units = g % 10;

      // Show zero hundreds for groups that are not the leading group
      const showZeroHundreds = i < groups.length - 1 && hundreds === 0 && g > 0;

      const groupText = readGroup(hundreds, tens, units, showZeroHundreds);
      if (groupText) {
        textParts.push(groupText + (SCALE[i] || ''));
      }
    }

    const result = textParts.join(' ');
    return result.charAt(0).toUpperCase() + result.slice(1);
  }

  // ── Format số với dấu chấm ngăn cách ─────────────────────────

  function formatNumber(value) {
    const num = parseInt(String(value).replace(/[^\d]/g, ''), 10);
    if (isNaN(num)) return '';
    return num.toLocaleString('vi-VN');
  }

  function parseNumber(formatted) {
    return parseInt(String(formatted).replace(/[^\d]/g, ''), 10) || 0;
  }

  // ── Khởi tạo cho một input ───────────────────────────────────

  function init(input, options = {}) {
    const suffix = options.suffix || ' đồng';
    const hiddenName = input.dataset.target || input.name;

    // Tạo hidden input để gửi giá trị thật
    let hiddenInput = input.form?.querySelector(`input[name="${hiddenName}"][type="hidden"]`);
    if (!hiddenInput && input.name) {
      hiddenInput = document.createElement('input');
      hiddenInput.type = 'hidden';
      hiddenInput.name = input.name;
      input.name = '';
      input.insertAdjacentElement('afterend', hiddenInput);
    }

    // Tạo div hiển thị bằng chữ
    let wordsDiv = input.parentElement?.querySelector('.money-words');
    if (!wordsDiv) {
      wordsDiv = document.createElement('div');
      wordsDiv.className = 'money-words';
      wordsDiv.style.display = 'none';
      input.insertAdjacentElement('afterend', wordsDiv);
      if (hiddenInput && hiddenInput.parentElement === input.parentElement) {
        hiddenInput.insertAdjacentElement('afterend', wordsDiv);
      }
    } else {
      wordsDiv.style.display = 'none';
    }

    function update() {
      const rawVal = input.value;
      const cursorPos = input.selectionStart;

      // Đếm số ký tự số trước con trỏ
      let digitsBeforeCursor = 0;
      for (let i = 0; i < cursorPos; i++) {
        if (/\d/.test(rawVal[i])) {
          digitsBeforeCursor++;
        }
      }

      const raw = parseNumber(rawVal);
      const formatted = raw > 0 ? formatNumber(raw) : '';

      input.value = formatted;

      // Tính toán vị trí con trỏ mới dựa trên số ký tự số đã đếm
      let newCursorPos = 0;
      let digitCount = 0;
      while (digitCount < digitsBeforeCursor && newCursorPos < formatted.length) {
        if (/\d/.test(formatted[newCursorPos])) {
          digitCount++;
        }
        newCursorPos++;
      }

      input.setSelectionRange(newCursorPos, newCursorPos);

      if (hiddenInput) {
        hiddenInput.value = raw > 0 ? raw : '';
      }

      if (raw > 0) {
        wordsDiv.textContent = numberToVietnamese(raw) + suffix;
        wordsDiv.style.display = '';
      } else {
        wordsDiv.textContent = '';
        wordsDiv.style.display = 'none';
      }
    }

    // Set initial value
    if (input.value) {
      const initialNum = parseNumber(input.value);
      if (initialNum > 0) {
        input.value = formatNumber(initialNum);
        if (hiddenInput) hiddenInput.value = initialNum;
        wordsDiv.textContent = numberToVietnamese(initialNum) + suffix;
        wordsDiv.style.display = '';
      } else {
        wordsDiv.style.display = 'none';
      }
    } else {
      wordsDiv.style.display = 'none';
    }

    input.addEventListener('input', update);

    // Ngăn chặn các phím không phải số
    input.addEventListener('keydown', (e) => {
      // Cho phép các phím chức năng
      if ([8, 9, 13, 27, 37, 38, 39, 40, 46].includes(e.keyCode)) return;
      if ((e.ctrlKey || e.metaKey) && [65, 67, 86, 88].includes(e.keyCode)) return;
      
      // Chặn nếu không phải chữ số
      if (e.key < '0' || e.key > '9') {
        e.preventDefault();
      }
    });

    // Xử lý sự kiện paste
    input.addEventListener('paste', (e) => {
      e.preventDefault();
      const pasted = (e.clipboardData || window.clipboardData).getData('text');
      const digits = pasted.replace(/[^\d]/g, '');
      document.execCommand('insertText', false, digits);
    });

    return { update, getNumericValue: () => parseNumber(input.value) };
  }

  function autoInit() {
    document.querySelectorAll('.money-format-input').forEach(input => {
      if (!input.dataset.moneyInitialized) {
        init(input);
        input.dataset.moneyInitialized = 'true';
      }
    });
  }

  document.addEventListener('DOMContentLoaded', autoInit);

  return { init, autoInit, numberToVietnamese, formatNumber, parseNumber };
})();
