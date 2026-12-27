/* ==========================================================================
   kOSb Shield & Keyboard — блокировка рекламы + vim-навигация для Chromium
   ==========================================================================
   Клавиши (работают, когда фокус не в поле ввода):
     j / k      — скролл вниз / вверх
     d / u      — половина экрана
     gg / G     — верх / низ страницы
     f / F      — подсказки ссылок: открыть здесь / в новой вкладке
     /          — поиск по странице (Enter — далее, Shift+Enter — назад)
     n / N      — следующее / предыдущее совпадение
     o          — открыть адрес или поисковый запрос
     yy         — скопировать URL страницы
     p / P      — открыть URL из буфера обмена (здесь / в новой вкладке)
     J / K      — следующая / предыдущая вкладка
     g0 / g$    — первая / последняя вкладка
     t / x      — новая вкладка / закрыть текущую
     R          — режим читалки (упрощение страницы)
     D          — тёмная тема для сайта
     S          — включить / выключить щит на сайте
     H / L      — назад / вперёд по истории
     r          — обновить страницу
     ?          — справка и счётчик заблокированного
     Esc        — закрыть панель / отменить

   Списки блокировки: rules/ads.json и rules/trackers.json (сеть),
   селекторы рекламных блоков: AD_SELECTORS ниже и content.css.
   ========================================================================== */

(() => {
  if (window.top !== window.self) return; // не трогаем iframe
  if (!document.body || !(document.documentElement instanceof HTMLElement)) return;

  const HAS_EXT = typeof chrome !== 'undefined' && chrome.runtime && chrome.runtime.id;
  const host = location.hostname || 'local';
  const SHIELD_KEY = 'kosb:shield:' + host;
  const DARK_KEY = 'kosb:dark:' + host;

  // ---------- Селекторы рекламных блоков (должны совпадать с content.css) ----------
  const AD_SELECTORS = [
    '.adsbygoogle', 'ins.adsbygoogle', '[id^="google_ads_iframe"]', '[id^="google_ads_"]',
    '[id^="div-gpt-ad"]', 'iframe[src*="doubleclick.net"]', 'iframe[src*="googlesyndication.com"]',
    'iframe[src*="adservice.google"]', '[data-ad-slot]', '[data-ad-client]', '[data-ad-format="auto"]',
    '.ad-banner', '.advertisement', '.advertising-block', '.ad-container', '.ads-container',
    '.ad-slot', '.ad-wrapper', '.ad-block', '.sponsored-ad', '[class^="ad-slot-"]', '[id^="ad-slot-"]',
    '[id^="ad-banner-"]', '[class*="advert-banner"]', '[aria-label="Advertisement"]',
    '[aria-label="Реклама"]'
  ];
  const AD_SELECTOR = AD_SELECTORS.join(',');

  // ---------- Состояние ----------
  let hintMode = false;
  let hintBuffer = '';
  let hintMap = {};
  let hintOverlays = [];
  let hintNewTab = false;
  let pendingG = false;
  let pendingY = false;

  let toastEl = null;
  let helpEl = null;
  let helpStats = null;
  let findBar = null;
  let findInput = null;
  let findCount = null;
  let promptEl = null;
  let promptInput = null;
  let readerEl = null;
  let readerOpen = false;

  let darkOn = false;
  let shieldOn = true;
  let cosmeticCount = 0;
  let reportedCosmetic = -1;

  let lastFindQuery = '';
  let findMatches = [];
  let findIndex = -1;

  // ---------- Мелкие помощники ----------
  function isEditable(el) {
    if (!el) return false;
    const tag = el.tagName && el.tagName.toLowerCase();
    return tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable;
  }

  function storageGet(keys, cb) {
    if (!HAS_EXT || !chrome.storage || !chrome.storage.local) { cb({}); return; }
    try {
      chrome.storage.local.get(keys, (res) => cb(res || {}));
    } catch (_) { cb({}); }
  }

  function storageSet(obj) {
    if (!HAS_EXT || !chrome.storage || !chrome.storage.local) return;
    try { chrome.storage.local.set(obj); } catch (_) {}
  }

  function sendToBackground(msg, cb) {
    if (!HAS_EXT) { if (cb) cb(null); return; }
    try {
      chrome.runtime.sendMessage(msg, (res) => {
        if (chrome.runtime.lastError) { if (cb) cb(null); return; }
        if (cb) cb(res);
      });
    } catch (_) { if (cb) cb(null); }
  }

  // ---------- Тост-индикатор ----------
  function toast(text) {
    if (!toastEl) {
      toastEl = document.createElement('div');
      toastEl.className = 'kosb-ui kosb-toast';
      document.documentElement.appendChild(toastEl);
    }
    toastEl.textContent = text;
    toastEl.classList.add('kosb-toast-show');
    clearTimeout(toastEl._t);
    toastEl._t = setTimeout(() => toastEl.classList.remove('kosb-toast-show'), 1500);
  }

  // ---------- Косметическая блокировка и счётчик ----------
  function countCosmetic() {
    if (!shieldOn) return 0;
    const nodes = document.querySelectorAll(AD_SELECTOR);
    const matched = new Set();
    let count = 0;
    for (const el of nodes) {
      if (el.closest('.kosb-ui, .kosb-reader')) continue;
      let parent = el.parentElement;
      let nested = false;
      while (parent) {
        if (matched.has(parent)) { nested = true; break; }
        parent = parent.parentElement;
      }
      if (nested) continue;
      matched.add(el);
      count++;
    }
    return count;
  }

  function reportCosmetic(force) {
    const count = countCosmetic();
    cosmeticCount = count;
    if (!force && count === reportedCosmetic) return;
    reportedCosmetic = count;
    sendToBackground({ type: 'kosb-cosmetic', count }, () => {});
  }

  let cosmeticTimer = null;
  function scheduleCosmeticScan() {
    if (cosmeticTimer) return;
    cosmeticTimer = setTimeout(() => {
      cosmeticTimer = null;
      reportCosmetic(false);
    }, 400);
  }

  function applyShield(on, silent) {
    shieldOn = on;
    document.documentElement.classList.toggle('kosb-shield-off', !on);
    storageSet({ [SHIELD_KEY]: on });
    reportCosmetic(true);
    if (!silent) toast(on ? 'Щит включён для ' + host : 'Щит выключен для ' + host);
  }

  // ---------- Подсказки ссылок ----------
  const LABELS = 'asdfghjklqwertyuiopzxcvbnm';

  function buildHints(newTab) {
    clearHints();
    const links = [...document.querySelectorAll('a[href], button, [role="button"], input, textarea, select')].filter((el) => {
      if (el.closest('.kosb-ui')) return false;
      const r = el.getBoundingClientRect();
      const style = getComputedStyle(el);
      return r.width > 0 && r.height > 0 &&
        r.top < innerHeight && r.bottom > 0 &&
        r.left < innerWidth && r.right > 0 &&
        style.visibility !== 'hidden' && style.display !== 'none' && style.opacity !== '0';
    }).slice(0, 240);

    if (!links.length) { toast('На экране нет ссылок'); return; }

    hintMode = true;
    hintNewTab = newTab;
    hintBuffer = '';

    // Если ссылок больше 26, все метки делаем двухбуквенными,
    // чтобы ни одна метка не была префиксом другой.
    const twoLetter = links.length > LABELS.length;

    links.forEach((el, i) => {
      const label = twoLetter
        ? LABELS[Math.floor(i / LABELS.length)] + LABELS[i % LABELS.length]
        : LABELS[i];

      const r = el.getBoundingClientRect();
      const span = document.createElement('span');
      span.className = 'kosb-ui kosb-hint' + (newTab ? ' kosb-hint-new' : '');
      span.textContent = label;
      span.style.setProperty('left', Math.max(2, r.left + 2) + 'px', 'important');
      span.style.setProperty('top', Math.max(2, r.top + 2) + 'px', 'important');
      document.documentElement.appendChild(span);
      hintOverlays.push(span);
      hintMap[label] = { el, overlay: span };
    });
  }

  function clearHints() {
    hintMode = false;
    hintBuffer = '';
    hintNewTab = false;
    hintMap = {};
    hintOverlays.forEach((s) => s.remove());
    hintOverlays = [];
  }

  function activateHint(target) {
    const el = target.el;
    const tag = el.tagName && el.tagName.toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable) {
      el.focus();
      el.click();
      return;
    }
    const href = el.href || (el.closest && el.closest('a[href]') && el.closest('a[href]').href);
    if (href) {
      if (hintNewTab) window.open(href, '_blank', 'noopener');
      else location.href = href;
      return;
    }
    el.click();
  }

  // ---------- Буфер обмена ----------
  function copyText(text, okMessage) {
    const done = () => toast(okMessage);
    const fallback = () => {
      try {
        const ta = document.createElement('textarea');
        ta.value = text;
        ta.className = 'kosb-ui';
        ta.style.setProperty('position', 'fixed', 'important');
        ta.style.setProperty('left', '-9999px', 'important');
        document.documentElement.appendChild(ta);
        ta.select();
        const ok = document.execCommand('copy');
        ta.remove();
        if (ok) done(); else toast('Не удалось скопировать');
      } catch (_) { toast('Не удалось скопировать'); }
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(done, fallback);
    } else {
      fallback();
    }
  }

  // ---------- Тёмная тема для сайтов ----------
  function pageIsDark() {
    const parse = (color) => {
      const m = /rgba?\(([^)]+)\)/.exec(color || '');
      if (!m) return null;
      const parts = m[1].split(',').map((s) => parseFloat(s));
      if (parts.length >= 4 && parts[3] === 0) return null;
      return parts;
    };
    for (const el of [document.body, document.documentElement]) {
      if (!el) continue;
      const rgb = parse(getComputedStyle(el).backgroundColor);
      if (!rgb) continue;
      const lum = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255;
      return lum < 0.4;
    }
    return false;
  }

  function applyDark(on, silent) {
    darkOn = on;
    const alreadyDark = on && pageIsDark();
    document.documentElement.classList.toggle('kosb-dark', on && !alreadyDark);
    document.documentElement.classList.toggle('kosb-dark-native', alreadyDark);
    if (!silent) {
      if (!on) toast('Тёмная тема выключена');
      else if (alreadyDark) toast('Сайт уже тёмный — включён color-scheme: dark');
      else toast('Тёмная тема включена');
    }
    storageSet({ [DARK_KEY]: on });
  }

  // ---------- Режим читалки ----------
  const READER_REMOVE = 'script, style, noscript, iframe, nav, aside, footer, header, form, button, svg, canvas, template, [role="navigation"], [role="complementary"], [role="banner"], [role="contentinfo"], [aria-hidden="true"]';
  const READER_KEEP_ATTR = new Set(['href', 'src', 'alt', 'title', 'colspan', 'rowspan', 'datetime', 'cite', 'start']);

  function pickReaderRoot() {
    const candidates = [...document.querySelectorAll('article, main, [role="main"], .post-content, .article-content, .entry-content, .post-body, .article-body, #content, .content, .post, .article')];
    let best = null;
    let bestScore = 0;
    for (const el of candidates) {
      if (el.closest('.kosb-ui, .kosb-reader')) continue;
      const text = (el.innerText || '').trim();
      if (text.length < 200) continue;
      const pLen = [...el.querySelectorAll('p')].reduce((sum, p) => sum + (p.innerText || '').trim().length, 0);
      const score = pLen * 1.5 + text.length * 0.2 - el.querySelectorAll('a').length * 10;
      if (score > bestScore) { bestScore = score; best = el; }
    }
    return best || document.body;
  }

  function cleanReaderElement(el) {
    for (const attr of [...el.attributes]) {
      const name = attr.name.toLowerCase();
      if (!READER_KEEP_ATTR.has(name)) el.removeAttribute(attr.name);
    }
    const tag = el.tagName.toLowerCase();
    if (tag === 'a') {
      const href = el.getAttribute('href') || '';
      if (!href || /^\s*(javascript|data|vbscript):/i.test(href)) {
        el.removeAttribute('href');
      } else {
        el.setAttribute('target', '_blank');
        el.setAttribute('rel', 'noopener noreferrer');
      }
    }
    if (tag === 'img') {
      const src = el.getAttribute('src') || '';
      if (src && !/^(https?:|data:image\/)/i.test(src)) el.removeAttribute('src');
      el.setAttribute('loading', 'lazy');
    }
  }

  function sanitizeReader(node) {
    const clone = node.cloneNode(true);
    clone.querySelectorAll(READER_REMOVE).forEach((n) => n.remove());
    clone.querySelectorAll(AD_SELECTOR).forEach((n) => n.remove());
    if (clone.nodeType === 1) cleanReaderElement(clone);
    clone.querySelectorAll('*').forEach(cleanReaderElement);
    return clone;
  }

  function openReader() {
    if (readerOpen) return;
    const root = pickReaderRoot();
    const h1 = document.querySelector('h1');
    const title = ((h1 && h1.innerText) || document.title || 'Без названия').trim();
    const sanitized = sanitizeReader(root);

    let content;
    if (root === document.body || root.tagName === 'BODY' || root.tagName === 'HTML') {
      content = document.createElement('div');
      while (sanitized.firstChild) content.appendChild(sanitized.firstChild);
    } else {
      content = sanitized;
    }

    readerEl = document.createElement('div');
    readerEl.className = 'kosb-reader';

    const page = document.createElement('div');
    page.className = 'kosb-reader-page';

    const titleEl = document.createElement('h1');
    titleEl.textContent = title;

    const meta = document.createElement('div');
    meta.className = 'kosb-reader-meta';
    meta.textContent = host + ' · ' + location.href;

    page.appendChild(titleEl);
    page.appendChild(meta);
    page.appendChild(content);

    const bar = document.createElement('div');
    bar.className = 'kosb-reader-bar';
    const closeBtn = document.createElement('button');
    closeBtn.type = 'button';
    closeBtn.className = 'kosb-reader-close';
    closeBtn.textContent = 'Выйти из читалки (R)';
    closeBtn.addEventListener('click', closeReader);
    bar.appendChild(closeBtn);

    readerEl.appendChild(page);
    readerEl.appendChild(bar);
    document.documentElement.appendChild(readerEl);
    readerOpen = true;
    readerEl.scrollTop = 0;
    toast('Режим читалки: R или Esc — выйти');
  }

  function closeReader() {
    if (!readerOpen) return;
    if (readerEl) readerEl.remove();
    readerEl = null;
    readerOpen = false;
    toast('Читалка закрыта');
  }

  function toggleReader() {
    if (readerOpen) closeReader();
    else openReader();
  }

  // ---------- Поиск по странице ----------
  function findRoot() {
    return readerOpen && readerEl ? readerEl : document.body;
  }

  function supportsHighlights() {
    return !!(window.CSS && CSS.highlights && typeof Highlight !== 'undefined');
  }

  function clearHighlights() {
    if (supportsHighlights()) {
      CSS.highlights.delete('kosb-find');
      CSS.highlights.delete('kosb-find-current');
    }
    findMatches = [];
    findIndex = -1;
  }

  function applyHighlights() {
    if (!supportsHighlights()) return;
    if (!findMatches.length) {
      CSS.highlights.delete('kosb-find');
      CSS.highlights.delete('kosb-find-current');
      return;
    }
    CSS.highlights.set('kosb-find', new Highlight(...findMatches));
    if (findIndex >= 0 && findMatches[findIndex]) {
      CSS.highlights.set('kosb-find-current', new Highlight(findMatches[findIndex]));
    } else {
      CSS.highlights.delete('kosb-find-current');
    }
  }

  function updateFindCount() {
    if (!findCount) return;
    findCount.textContent = findMatches.length
      ? (findIndex + 1) + '/' + findMatches.length
      : '0/0';
  }

  function scrollToMatch() {
    const range = findMatches[findIndex];
    if (!range) return;
    const el = range.startContainer.parentElement;
    if (el) el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'smooth' });
  }

  function runFind(query, direction) {
    const q = (query || '').trim();
    if (!q) { clearHighlights(); updateFindCount(); return; }
    const root = findRoot();
    if (!root) return;

    const lower = q.toLowerCase();
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        const parent = node.parentElement;
        if (!parent) return NodeFilter.FILTER_REJECT;
        const tag = parent.tagName;
        if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'NOSCRIPT' || tag === 'TEXTAREA') {
          return NodeFilter.FILTER_REJECT;
        }
        if (parent.closest('.kosb-ui')) return NodeFilter.FILTER_REJECT;
        if (!node.nodeValue || !node.nodeValue.trim()) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }
    });

    const matches = [];
    let node;
    while ((node = walker.nextNode())) {
      const text = node.nodeValue.toLowerCase();
      let from = 0;
      let idx;
      while ((idx = text.indexOf(lower, from)) !== -1) {
        const range = document.createRange();
        range.setStart(node, idx);
        range.setEnd(node, idx + q.length);
        matches.push(range);
        from = idx + q.length;
        if (matches.length >= 1000) break;
      }
      if (matches.length >= 1000) break;
    }

    findMatches = matches;
    if (!matches.length) {
      findIndex = -1;
      applyHighlights();
      updateFindCount();
      return;
    }

    if (direction === 'prev') {
      findIndex = findIndex < 0 ? matches.length - 1 : (findIndex - 1 + matches.length) % matches.length;
    } else if (direction === 'next') {
      findIndex = findIndex < 0 ? 0 : (findIndex + 1) % matches.length;
    } else {
      findIndex = 0;
    }
    applyHighlights();
    updateFindCount();
    scrollToMatch();
  }

  function openFindBar() {
    if (!findBar) {
      findBar = document.createElement('div');
      findBar.className = 'kosb-ui kosb-findbar';

      findInput = document.createElement('input');
      findInput.type = 'text';
      findInput.className = 'kosb-input';
      findInput.placeholder = 'Поиск по странице…';
      findInput.setAttribute('aria-label', 'Поиск по странице');

      findCount = document.createElement('span');
      findCount.className = 'kosb-findcount';
      findCount.textContent = '0/0';

      findBar.appendChild(findInput);
      findBar.appendChild(findCount);
      document.documentElement.appendChild(findBar);

      let timer = null;
      findInput.addEventListener('input', () => {
        clearTimeout(timer);
        timer = setTimeout(() => {
          lastFindQuery = findInput.value;
          runFind(lastFindQuery, 'first');
        }, 120);
      });
      findInput.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          closeFindBar();
        } else if (e.key === 'Enter') {
          e.preventDefault();
          e.stopPropagation();
          lastFindQuery = findInput.value;
          runFind(lastFindQuery, e.shiftKey ? 'prev' : 'next');
        }
      });
    }
    findBar.style.display = 'flex';
    findInput.focus();
    findInput.select();
  }

  function closeFindBar() {
    if (findBar) findBar.style.display = 'none';
    clearHighlights();
    updateFindCount();
    if (document.activeElement === findInput && findInput) findInput.blur();
  }

  function repeatFind(direction) {
    if (!lastFindQuery) return;
    runFind(lastFindQuery, direction);
    if (!findMatches.length) toast('Не найдено: ' + lastFindQuery);
    else toast('Совпадение ' + (findIndex + 1) + ' из ' + findMatches.length);
  }

  // ---------- Командная строка (o) ----------
  function looksLikeUrl(value) {
    if (/\s/.test(value)) return false;
    if (/^(https?:\/\/|file:\/\/|about:)/i.test(value)) return true;
    if (/^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/|$)/i.test(value)) return true;
    if (/^\d{1,3}(\.\d{1,3}){3}(:\d+)?(\/|$)/.test(value)) return true;
    return /^[^\s/:]+\.[a-z]{2,}(:\d+)?(\/.*)?$/i.test(value);
  }

  function navigateTo(value) {
    const v = (value || '').trim();
    if (!v) return;
    if (/^(https?:\/\/|file:\/\/|about:)/i.test(v)) { location.href = v; return; }
    if (looksLikeUrl(v)) { location.href = 'https://' + v; return; }
    location.href = 'https://duckduckgo.com/?q=' + encodeURIComponent(v);
  }

  function openPrompt() {
    if (!promptEl) {
      promptEl = document.createElement('div');
      promptEl.className = 'kosb-ui kosb-prompt';

      promptInput = document.createElement('input');
      promptInput.type = 'text';
      promptInput.className = 'kosb-input';
      promptInput.placeholder = 'Адрес или поисковый запрос…';
      promptInput.setAttribute('aria-label', 'Адрес или поисковый запрос');

      promptEl.appendChild(promptInput);
      document.documentElement.appendChild(promptEl);

      promptInput.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          closePrompt();
        } else if (e.key === 'Enter') {
          e.preventDefault();
          e.stopPropagation();
          const value = promptInput.value.trim();
          closePrompt();
          navigateTo(value);
        }
      });
    }
    promptEl.style.display = 'flex';
    promptInput.value = '';
    promptInput.focus();
  }

  function closePrompt() {
    if (promptEl) promptEl.style.display = 'none';
    if (document.activeElement === promptInput && promptInput) promptInput.blur();
  }

  function openClipboard(newTab) {
    if (!navigator.clipboard || !navigator.clipboard.readText) {
      toast('Буфер обмена недоступен');
      return;
    }
    navigator.clipboard.readText().then((text) => {
      const value = (text || '').trim();
      if (!value) { toast('Буфер обмена пуст'); return; }
      if (!looksLikeUrl(value)) { toast('В буфере обмена не URL'); return; }
      const url = /^(https?:\/\/|file:\/\/|about:)/i.test(value) ? value : 'https://' + value;
      if (newTab) window.open(url, '_blank', 'noopener');
      else location.href = url;
    }).catch(() => toast('Нет доступа к буферу обмена'));
  }

  // ---------- Вкладки ----------
  function sendTab(action) {
    sendToBackground({ type: 'kosb-tab', action }, (res) => {
      if (!res || !res.ok) toast('Команда вкладки недоступна');
    });
  }

  // ---------- Прокрутка (учитывает открытую читалку) ----------
  function scrollByY(dy, behavior) {
    if (readerOpen && readerEl) readerEl.scrollBy({ top: dy, behavior });
    else window.scrollBy({ top: dy, behavior });
  }

  function scrollToTop() {
    if (readerOpen && readerEl) readerEl.scrollTo({ top: 0, behavior: 'smooth' });
    else window.scrollTo({ top: 0, behavior: 'smooth' });
  }

  function scrollToBottom() {
    if (readerOpen && readerEl) readerEl.scrollTo({ top: readerEl.scrollHeight, behavior: 'smooth' });
    else window.scrollTo({ top: document.documentElement.scrollHeight, behavior: 'smooth' });
  }

  // ---------- Справка (?): клавиши и счётчик ----------
  const HELP_ROWS = [
    ['j / k', 'скролл вниз / вверх'],
    ['d / u', 'половина экрана'],
    ['gg / G', 'верх / низ страницы'],
    ['f / F', 'подсказки ссылок: здесь / в новой вкладке'],
    ['/', 'поиск по странице (Enter — далее, Shift+Enter — назад)'],
    ['n / N', 'следующее / предыдущее совпадение'],
    ['o', 'открыть адрес или поисковый запрос'],
    ['yy', 'скопировать URL страницы'],
    ['p / P', 'открыть URL из буфера (здесь / в новой вкладке)'],
    ['J / K', 'следующая / предыдущая вкладка'],
    ['g0 / g$', 'первая / последняя вкладка'],
    ['t / x', 'новая вкладка / закрыть текущую'],
    ['R', 'режим читалки'],
    ['D', 'тёмная тема для сайта'],
    ['S', 'включить / выключить щит на сайте'],
    ['H / L', 'назад / вперёд по истории'],
    ['r', 'обновить страницу'],
    ['?', 'эта справка'],
    ['Esc', 'закрыть панель / отменить']
  ];

  function refreshHelpStats() {
    if (!helpStats) return;
    sendToBackground({ type: 'kosb-stats' }, (res) => {
      if (!helpStats) return;
      if (res) {
        helpStats.textContent = 'На странице заблокировано: ' + res.page +
          ' (сеть: ' + res.network + ', скрыто блоков: ' + res.cosmetic + ')' +
          ' · всего: ' + res.total;
      } else {
        helpStats.textContent = 'Скрыто рекламных блоков на странице: ' + cosmeticCount;
      }
    });
  }

  function openHelp() {
    if (!helpEl) {
      helpEl = document.createElement('div');
      helpEl.className = 'kosb-ui kosb-help';

      const card = document.createElement('div');
      card.className = 'kosb-help-card';

      const title = document.createElement('div');
      title.className = 'kosb-help-title';
      title.textContent = 'kOSb Shield & Keyboard';
      card.appendChild(title);

      const grid = document.createElement('div');
      grid.className = 'kosb-help-grid';
      for (const [keys, desc] of HELP_ROWS) {
        const k = document.createElement('kbd');
        k.textContent = keys;
        const d = document.createElement('span');
        d.textContent = desc;
        grid.appendChild(k);
        grid.appendChild(d);
      }
      card.appendChild(grid);

      helpStats = document.createElement('div');
      helpStats.className = 'kosb-help-stats';
      helpStats.textContent = 'Скрыто рекламных блоков на странице: ' + cosmeticCount;
      card.appendChild(helpStats);

      const foot = document.createElement('div');
      foot.className = 'kosb-help-foot';
      foot.textContent = 'Esc или ? — закрыть. Списки блокировки: rules/ads.json, rules/trackers.json; селекторы: content.css.';
      card.appendChild(foot);

      helpEl.appendChild(card);
      helpEl.addEventListener('click', (e) => { if (e.target === helpEl) closeHelp(); });
      document.documentElement.appendChild(helpEl);
    }
    helpEl.style.display = 'flex';
    reportCosmetic(true);
    refreshHelpStats();
  }

  function closeHelp() {
    if (helpEl) helpEl.style.display = 'none';
  }

  // ---------- Обработка клавиш ----------
  document.addEventListener('keydown', (e) => {
    if (isEditable(e.target)) return;
    if (e.ctrlKey || e.metaKey || e.altKey) return;

    const key = e.key;

    // Режим подсказок ссылок
    if (hintMode) {
      if (key === 'Escape') { e.preventDefault(); clearHints(); return; }
      if (key.length !== 1) return;
      e.preventDefault();
      hintBuffer += key.toLowerCase();
      if (hintMap[hintBuffer]) {
        const target = hintMap[hintBuffer];
        clearHints();
        activateHint(target);
        return;
      }
      const hasPrefix = Object.keys(hintMap).some((label) => label.startsWith(hintBuffer));
      if (!hasPrefix) hintBuffer = '';
      return;
    }

    // Вторая клавиша для gg / g0 / g$
    if (pendingG) {
      pendingG = false;
      if (key === 'g') { e.preventDefault(); scrollToTop(); return; }
      if (key === '0') { e.preventDefault(); sendTab('first'); return; }
      if (key === '$') { e.preventDefault(); sendTab('last'); return; }
    }

    // Вторая клавиша для yy
    if (pendingY) {
      pendingY = false;
      if (key === 'y') { e.preventDefault(); copyText(location.href, 'URL скопирован'); return; }
    }

    switch (key) {
      case 'j': e.preventDefault(); scrollByY(60, 'instant'); break;
      case 'k': e.preventDefault(); scrollByY(-60, 'instant'); break;
      case 'd': e.preventDefault(); scrollByY(innerHeight / 2, 'smooth'); break;
      case 'u': e.preventDefault(); scrollByY(-innerHeight / 2, 'smooth'); break;
      case 'G': e.preventDefault(); scrollToBottom(); break;
      case 'g':
        pendingG = true;
        setTimeout(() => { pendingG = false; }, 700);
        break;
      case 'f':
        e.preventDefault();
        buildHints(false);
        if (hintMode) toast('Ссылки: буквы — открыть, Esc — отмена');
        break;
      case 'F':
        e.preventDefault();
        buildHints(true);
        if (hintMode) toast('Ссылки: буквы — открыть в новой вкладке');
        break;
      case 'r': location.reload(); break;
      case 'H': history.back(); break;
      case 'L': history.forward(); break;
      case 'y':
        pendingY = true;
        setTimeout(() => { pendingY = false; }, 700);
        break;
      case '/': e.preventDefault(); openFindBar(); break;
      case 'n': e.preventDefault(); repeatFind('next'); break;
      case 'N': e.preventDefault(); repeatFind('prev'); break;
      case 'o': e.preventDefault(); openPrompt(); break;
      case 'p': e.preventDefault(); openClipboard(false); break;
      case 'P': e.preventDefault(); openClipboard(true); break;
      case 'J': e.preventDefault(); sendTab('next'); break;
      case 'K': e.preventDefault(); sendTab('prev'); break;
      case 't': e.preventDefault(); sendTab('new'); break;
      case 'x': e.preventDefault(); sendTab('close'); break;
      case 'R': e.preventDefault(); toggleReader(); break;
      case 'D': e.preventDefault(); applyDark(!darkOn, false); break;
      case 'S': e.preventDefault(); applyShield(!shieldOn, false); break;
      case '?':
        e.preventDefault();
        if (helpEl && helpEl.style.display !== 'none') closeHelp();
        else openHelp();
        break;
      case 'Escape':
        if (readerOpen) closeReader();
        if (helpEl && helpEl.style.display !== 'none') closeHelp();
        clearHints();
        break;
      default:
        break;
    }
  }, true);

  // Подсказки привязаны к координатам экрана — при прокрутке прячем их.
  window.addEventListener('scroll', () => { if (hintMode) clearHints(); }, { passive: true });
  window.addEventListener('resize', () => { if (hintMode) clearHints(); }, { passive: true });

  // Следим за динамически добавляемыми рекламными блоками.
  const observer = new MutationObserver((mutations) => {
    for (const m of mutations) {
      if (m.addedNodes && m.addedNodes.length) { scheduleCosmeticScan(); break; }
    }
  });
  observer.observe(document.documentElement, { childList: true, subtree: true });

  // Восстанавливаем настройки сайта (щит и тёмная тема).
  storageGet([SHIELD_KEY, DARK_KEY], (res) => {
    if (res[SHIELD_KEY] === false) applyShield(false, true);
    else reportCosmetic(true);
    if (res[DARK_KEY] === true) applyDark(true, true);
  });

  // Пасхалка: открой консоль — увидишь это
  console.log('%c kOSb Shield & Keyboard v2.0 ', 'background:#d98b5f;color:#140b07;font-weight:bold;');
  console.log('j/k/d/u/gg/G/f/F/yy/H/L/r + / n N o p P J K g0 g$ t x R D S ?. Всё ещё кипяток.');
})();
