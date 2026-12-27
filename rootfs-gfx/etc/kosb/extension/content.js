/* ==========================================================================
   kOSb Keyboard — vim-подобная навигация для Chromium (Vimium-lite)
   ==========================================================================
   j/k      — скролл вниз/вверх
   d/u      — половина экрана
   gg / G   — верх / низ страницы
   f        — подсказки ссылок (открыть в текущей вкладке)
   F        — подсказки ссылок (открыть в новой вкладке)
   r        — обновить
   H/L      — назад/вперёд по истории
   yy       — скопировать текущий URL
   Esc      — отменить подсказки

   Код простой и открытый. Переписывай под себя.
   ========================================================================== */

(() => {
  if (window.top !== window.self) return; // не трогаем iframe

  let hintMode = false;
  let hintBuffer = '';
  let hintMap = {};       // label -> { el, overlay }
  let hintOverlays = [];
  let hintNewTab = false; // F открывает в новой вкладке
  let pendingG = false;   // для gg
  let pendingY = false;   // для yy

  // Проверка: не мешаем вводу текста
  function isEditable(el) {
    if (!el) return false;
    const tag = el.tagName?.toLowerCase();
    return tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable;
  }

  // ---------- Подсказки ссылок ----------
  const LABELS = 'asdfghjklqwertyuiopzxcvbnm';

  function buildHints(newTab = false) {
    clearHints();
    const links = [...document.querySelectorAll('a[href], button, [role="button"], input, textarea, select')].filter(a => {
      const r = a.getBoundingClientRect();
      const style = window.getComputedStyle(a);
      return r.width > 0 && r.height > 0 && r.top < innerHeight && r.bottom > 0 &&
             r.left < innerWidth && r.right > 0 && style.visibility !== 'hidden' && style.display !== 'none';
    }).slice(0, 240);

    hintMode = true;
    hintNewTab = newTab;
    hintBuffer = '';

    links.forEach((a, i) => {
      const r = a.getBoundingClientRect();
      // Однобуквенные до 26, дальше двухбуквенные
      const label = i < LABELS.length
        ? LABELS[i]
        : LABELS[Math.floor(i / LABELS.length) - 1] + LABELS[i % LABELS.length];

      const span = document.createElement('span');
      span.textContent = label;
      span.style.cssText = `
        position: fixed;
        left: ${Math.max(2, r.left + 2)}px;
        top: ${Math.max(2, r.top + 2)}px;
        background: ${newTab ? '#d98b5f' : '#e0a97a'};
        color: #1a110b;
        font-family: 'JetBrains Mono', monospace;
        font-size: 11px;
        font-weight: 700;
        padding: 1px 4px;
        border-radius: 2px;
        z-index: 2147483647;
        pointer-events: none;
        box-shadow: 0 0 0 1px #1a110b;
      `;
      document.documentElement.appendChild(span);
      hintOverlays.push(span);
      hintMap[label] = { el: a, overlay: span };
    });
  }

  function clearHints() {
    hintMode = false;
    hintBuffer = '';
    hintNewTab = false;
    hintMap = {};
    hintOverlays.forEach(s => s.remove());
    hintOverlays = [];
  }

  function activateHint(target) {
    const el = target.el;
    const tag = el.tagName?.toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable) {
      el.focus(); el.click();
      return;
    }
    const href = el.href || el.closest?.('a[href]')?.href;
    if (hintNewTab && href) { window.open(href, '_blank', 'noopener'); return; }
    if (href) { location.href = href; return; }
    el.click();
  }

  // ---------- Тост-индикатор ----------
  let toastEl = null;
  function toast(text) {
    if (!toastEl) {
      toastEl = document.createElement('div');
      toastEl.style.cssText = `
        position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%);
        background: #1a110b; color: #eadccb; border: 1px solid #3a2819;
        font-family: 'JetBrains Mono', monospace; font-size: 12px;
        padding: 6px 14px; z-index: 2147483647; pointer-events: none;
        transition: opacity .2s;
      `;
      document.documentElement.appendChild(toastEl);
    }
    toastEl.textContent = text;
    toastEl.style.opacity = '1';
    clearTimeout(toastEl._t);
    toastEl._t = setTimeout(() => { toastEl.style.opacity = '0'; }, 1200);
  }

  // ---------- Обработка клавиш ----------
  document.addEventListener('keydown', (e) => {
    if (isEditable(e.target)) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;

    const key = e.key;

    // Режим подсказок
    if (hintMode) {
      if (key === 'Escape') { clearHints(); return; }
      hintBuffer += key.toLowerCase();
      // Точное совпадение — активируем цель
      if (hintMap[hintBuffer]) {
        const target = hintMap[hintBuffer];
        clearHints();
        activateHint(target);
        return;
      }
      // Есть ли совпадения по префиксу?
      const hasPrefix = Object.keys(hintMap).some(l => l.startsWith(hintBuffer));
      if (!hasPrefix) { hintBuffer = ''; }
      return;
    }

    switch (key) {
      case 'j': window.scrollBy({ top: 60, behavior: 'instant' }); break;
      case 'k': window.scrollBy({ top: -60, behavior: 'instant' }); break;
      case 'd': window.scrollBy({ top: innerHeight / 2, behavior: 'smooth' }); break;
      case 'u': window.scrollBy({ top: -innerHeight / 2, behavior: 'smooth' }); break;
      case 'G': window.scrollTo({ top: document.body.scrollHeight, behavior: 'smooth' }); pendingG = false; break;
      case 'g':
        if (pendingG) { window.scrollTo({ top: 0, behavior: 'smooth' }); pendingG = false; }
        else { pendingG = true; setTimeout(() => pendingG = false, 600); }
        break;
      case 'f':
        e.preventDefault();
        buildHints(false);
        toast('Ссылки: буквы — открыть, Esc — отмена');
        break;
      case 'F':
        e.preventDefault();
        buildHints(true);
        toast('Ссылки: буквы — открыть в новой вкладке');
        break;
      case 'r': location.reload(); break;
      case 'H': history.back(); break;
      case 'L': history.forward(); break;
      case 'y':
        if (pendingY) {
          pendingY = false;
          const url = location.href;
          navigator.clipboard?.writeText(url).catch(() => {});
          toast('URL скопирован');
        } else {
          pendingY = true; setTimeout(() => pendingY = false, 600);
        }
        break;
      case 'Escape':
        clearHints(); pendingG = false; pendingY = false;
        break;
      default:
        pendingG = false; pendingY = false;
    }
  }, true);

  // Пасхалка: открой консоль — увидишь это
  console.log('%c kOSb Keyboard v1.1 ', 'background:#d98b5f;color:#140b07;font-weight:bold;');
  console.log('j/k/d/u/gg/G/f/F/H/L/r/yy. Всё ещё кипяток.');
})();
