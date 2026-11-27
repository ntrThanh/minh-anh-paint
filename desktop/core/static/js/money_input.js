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

  const MAX_DIGITS = 13; // tới hàng nghìn tỷ, an toàn với số JS

  function onlyDigits(value) {
    return String(value ?? '').replace(/[^\d]/g, '').replace(/^0+(?=\d)/, '').slice(0, MAX_DIGITS);
  }

  function formatNumber(value) {
    const digits = typeof value === 'number' ? String(Math.round(Math.max(0, value))) : onlyDigits(value);
    if (!digits || /^0+$/.test(digits)) return digits ? '0' : '';
    return digits.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
  }

  function parseNumber(formatted) {
    return parseInt(onlyDigits(formatted), 10) || 0;
  }

  /**
   * Gắn định dạng tiền vào một ô nhập.
   * - Không đụng vào ô khi bộ gõ tiếng Việt (Unikey, ibus-bamboo...) đang soạn chữ
   * - Chỉ ghi lại value khi thực sự khác -> con trỏ không nhảy
   * - Giữ vị trí con trỏ theo số chữ số đứng trước nó
   */
  function attach(input, onFormat) {
    if (input.dataset.moneyAttached) return;
    input.dataset.moneyAttached = '1';
    input.setAttribute('inputmode', 'numeric');
    input.setAttribute('autocomplete', 'off');
    let composing = false;

    const format = () => {
      const value = input.value;
      const caret = input.selectionStart ?? value.length;
      const digitsBefore = onlyDigits(value.slice(0, caret)).length;
      const formatted = formatNumber(value);
      if (formatted !== value) {
        input.value = formatted;
        let pos = 0;
        let seen = 0;
        while (seen < digitsBefore && pos < formatted.length) {
          if (/\d/.test(formatted[pos])) seen++;
          pos++;
        }
        if (document.activeElement === input) input.setSelectionRange(pos, pos);
      }
      if (onFormat) onFormat(parseNumber(formatted), formatted);
    };

    // Chặn ký tự không phải số (không chặn khi bộ gõ đang soạn)
    input.addEventListener('beforeinput', (e) => {
      if (e.isComposing || composing) return;
      if (e.inputType && e.inputType.startsWith('insert') && e.data && /[^\d.,\s]/.test(e.data)) {
        e.preventDefault();
      }
    });
    input.addEventListener('compositionstart', () => { composing = true; });
    input.addEventListener('compositionend', () => { composing = false; format(); });
    input.addEventListener('input', (e) => {
      if (e.isComposing || composing) return;
      format();
    });
    input.addEventListener('blur', format);
    return format;
  }

  // ── Khởi tạo cho một input ───────────────────────────────────

  function init(input, options = {}) {
    const suffix = options.suffix || ' đồng';
    const hiddenName = input.dataset.target || input.name;

    // Ô ẩn chứa giá trị số thật để gửi lên server
    let hiddenInput = input.form?.querySelector(`input[name="${hiddenName}"][type="hidden"]`);
    if (!hiddenInput && input.name) {
      hiddenInput = document.createElement('input');
      hiddenInput.type = 'hidden';
      hiddenInput.name = input.name;
      input.name = '';
      input.insertAdjacentElement('afterend', hiddenInput);
    }

    // Dòng hiển thị số tiền bằng chữ
    let wordsDiv = input.parentElement?.querySelector('.money-words');
    if (!wordsDiv) {
      wordsDiv = document.createElement('div');
      wordsDiv.className = 'money-words';
      (hiddenInput && hiddenInput.parentElement === input.parentElement ? hiddenInput : input)
        .insertAdjacentElement('afterend', wordsDiv);
    }
    wordsDiv.style.display = 'none';

    const update = attach(input, (raw) => {
      if (hiddenInput) hiddenInput.value = raw > 0 ? raw : '';
      if (raw > 0) {
        wordsDiv.textContent = numberToVietnamese(raw) + suffix;
        wordsDiv.style.display = '';
      } else {
        wordsDiv.textContent = '';
        wordsDiv.style.display = 'none';
      }
    });
    update();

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

  return { init, attach, autoInit, numberToVietnamese, formatNumber, parseNumber };
})();
