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
     yy / yt    — скопировать URL / заголовок страницы
     p / P      — открыть URL из буфера обмена (здесь / в новой вкладке)
     J / K      — следующая / предыдущая вкладка
     g0 / g$    — первая / последняя вкладка
     1…9        — перейти к вкладке по номеру (9 — последняя)
     T          — поиск по вкладкам (также Ctrl+Shift+A)
     t / x      — новая вкладка / закрыть текущую
     R          — режим читалки (упрощение страницы)
     D          — тёмная тема для сайта
     S          — включить / выключить щит на сайте
     I          — режим «только текст» (скрыть картинки)
     + / - / 0  — масштаб страницы больше / меньше / сброс
     H / L      — назад / вперёд по истории
     r          — обновить страницу
     ,          — настройки kOSb (также Ctrl+,)
     B          — счётчик заблокированного на странице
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
  const TEXTONLY_KEY = 'kosb:textonly:' + host;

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
  let settings = { ...KOSB_DEFAULTS };
  let siteShieldOverride = null; // null — действует глобальная настройка
  let siteDarkOverride = null;
  let textOnlyOn = false;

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

  let tabSearchEl = null;
  let tabSearchInput = null;
  let tabSearchList = null;
  let tabSearchTabs = [];
  let tabSearchIndex = 0;

  let darkOn = false;
  let shieldOn = true;
  let cosmeticCount = 0;
  let reportedCosmetic = -1;

  let privacyChip = null;
  let privacyChipStats = null;
  let groupPromptEl = null;
  let groupPromptInput = null;
  let groupPromptColor = 'blue';
  const GROUP_COLORS = ['grey', 'blue', 'red', 'yellow', 'green', 'pink', 'purple', 'cyan', 'orange'];

  let lastFindQuery = '';
  let findMatches = [];
  let findIndex = -1;

  // ---------- Мелкие помощники ----------
  function isEditable(el) {
    if (!el) return false;
    const tag = el.tagName && el.tagName.toLowerCase();
    return tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable;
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

  // Щит: глобальная настройка adblock + переопределение для сайта.
  function applyShieldState(silent) {
    shieldOn = settings.adblock && siteShieldOverride !== false;
    document.documentElement.classList.toggle('kosb-shield-off', !shieldOn);
    reportCosmetic(true);
    if (!silent) toast(shieldOn ? 'Щит включён для ' + host : 'Щит выключен для ' + host);
  }

  // ---------- Счётчик приватности на странице ----------
  function updatePrivacyChip(stats) {
    if (!stats) return;
    privacyChipStats = stats;
    if (!settings.showPrivacyCounter) {
      if (privacyChip) privacyChip.style.display = 'none';
      return;
    }
    if (!privacyChip) {
      privacyChip = document.createElement('button');
      privacyChip.type = 'button';
      privacyChip.className = 'kosb-ui kosb-privacy-chip';
      privacyChip.title = 'Счётчик приватности kOSb — нажмите для подробностей';
      privacyChip.setAttribute('aria-label', 'Счётчик приватности kOSb');
      privacyChip.addEventListener('click', () => {
        refreshPrivacyChip();
        showBlockedStats();
      });
      document.documentElement.appendChild(privacyChip);
    }
    privacyChip.style.display = 'flex';
    const count = Number(stats.page) || 0;
    const parts = ['Щит ' + (count > 999 ? '999+' : count)];
    if (stats.https) parts.push('HTTPS ' + stats.https);
    if (stats.referrer) parts.push('Referer ' + stats.referrer);
    privacyChip.textContent = parts.join(' · ');
    privacyChip.classList.toggle('kosb-privacy-chip-active', count > 0 || stats.https > 0 || stats.referrer > 0);
  }

  function refreshPrivacyChip() {
    if (!settings.showPrivacyCounter) {
      if (privacyChip) privacyChip.style.display = 'none';
      return;
    }
    sendToBackground({ type: 'kosb-stats' }, (res) => {
      if (res) updatePrivacyChip(res);
    });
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
    // Наш собственный класс kosb-dark меняет фон html на тёмный — временно
    // снимаем его, чтобы не принять уже затемнённую нами страницу за тёмную.
    const root = document.documentElement;
    const hadDark = root.classList.contains('kosb-dark');
    if (hadDark) root.classList.remove('kosb-dark');
    try {
      for (const el of [document.body, root]) {
        if (!el) continue;
        const rgb = parse(getComputedStyle(el).backgroundColor);
        if (!rgb) continue;
        const lum = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255;
        return lum < 0.4;
      }
      return false;
    } finally {
      if (hadDark) root.classList.add('kosb-dark');
    }
  }

  function setDark(on, silent, persist) {
    darkOn = on;
    const alreadyDark = on && pageIsDark();
    document.documentElement.classList.toggle('kosb-dark', on && !alreadyDark);
    document.documentElement.classList.toggle('kosb-dark-native', alreadyDark);
    if (!silent) {
      if (!on) toast('Тёмная тема выключена');
      else if (alreadyDark) toast('Сайт уже тёмный — включён color-scheme: dark');
      else toast('Тёмная тема включена');
    }
    if (persist) kosbLocalSet({ [DARK_KEY]: on });
  }

  function applyDarkState(silent) {
    const on = siteDarkOverride !== null ? siteDarkOverride : settings.darkSites;
    setDark(on, silent, false);
  }

  // ---------- Режим «только текст» ----------
  function applyTextOnly(on, silent) {
    textOnlyOn = on;
    document.documentElement.classList.toggle('kosb-text-only', on);
    if (!silent) toast(on ? 'Только текст: картинки скрыты' : 'Картинки снова видны');
  }

  // ---------- Режим читалки ----------
  const READER_REMOVE = 'script, style, noscript, iframe, nav, aside, footer, header, form, button, svg, canvas, template, [role="navigation"], [role="complementary"], [role="banner"], [role="contentinfo"], [aria-hidden="true"]';
  const READER_KEEP_ATTR = new Set(['href', 'src', 'alt', 'title', 'colspan', 'rowspan', 'datetime', 'cite', 'start']);

  function readerFontPx() {
    return Math.max(14, Math.round(settings.fontSize * 1.2));
  }

  function updateReaderFontSize() {
    if (!readerEl) return;
    readerEl.style.setProperty('--kosb-reader-font-size', readerFontPx() + 'px');
  }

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
    if (!settings.readerEnabled) {
      toast('Читалка выключена в настройках');
      return;
    }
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
    updateReaderFontSize();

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
    const el = range.startContainer.parentElement || range.startContainer.parentNode;
    if (el && el.scrollIntoView) el.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'smooth' });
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
  function navigateTo(value) {
    const v = (value || '').trim();
    if (!v) return;
    if (/^(https?:\/\/|file:\/\/|about:)/i.test(v)) { location.href = v; return; }
    if (kosbLooksLikeUrl(v)) { location.href = 'https://' + v; return; }
    const engine = KOSB_ENGINES[settings.engine] || KOSB_ENGINES.ddg;
    location.href = engine.url + encodeURIComponent(v);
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
    const engine = KOSB_ENGINES[settings.engine] || KOSB_ENGINES.ddg;
    promptInput.placeholder = 'Адрес или поиск (' + engine.name + ')…';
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
      if (!kosbLooksLikeUrl(value)) { toast('В буфере обмена не URL'); return; }
      const url = /^(https?:\/\/|file:\/\/|about:)/i.test(value) ? value : 'https://' + value;
      if (newTab) window.open(url, '_blank', 'noopener');
      else location.href = url;
    }).catch(() => toast('Нет доступа к буферу обмена'));
  }

  // ---------- Группа вкладок (Ctrl+Shift+G) ----------
  function openGroupPrompt() {
    if (!groupPromptEl) {
      groupPromptEl = document.createElement('div');
      groupPromptEl.className = 'kosb-ui kosb-group-prompt';

      const card = document.createElement('div');
      card.className = 'kosb-group-card';

      const title = document.createElement('div');
      title.className = 'kosb-group-title';
      title.textContent = 'Группа вкладок';

      groupPromptInput = document.createElement('input');
      groupPromptInput.type = 'text';
      groupPromptInput.className = 'kosb-input';
      groupPromptInput.placeholder = 'Название группы (необязательно)';
      groupPromptInput.maxLength = 40;
      groupPromptInput.setAttribute('aria-label', 'Название группы вкладок');

      const colors = document.createElement('div');
      colors.className = 'kosb-group-colors';
      GROUP_COLORS.forEach((color) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'kosb-group-color kosb-group-color-' + color;
        btn.dataset.color = color;
        btn.title = color;
        btn.setAttribute('aria-label', 'Цвет группы: ' + color);
        btn.addEventListener('click', () => {
          groupPromptColor = color;
          colors.querySelectorAll('.kosb-group-color').forEach((b) => {
            b.classList.toggle('selected', b.dataset.color === color);
          });
        });
        colors.appendChild(btn);
      });

      const actions = document.createElement('div');
      actions.className = 'kosb-group-actions';
      const ok = document.createElement('button');
      ok.type = 'button';
      ok.className = 'kosb-group-ok';
      ok.textContent = 'Создать группу';
      ok.addEventListener('click', submitGroupPrompt);
      const cancel = document.createElement('button');
      cancel.type = 'button';
      cancel.className = 'kosb-group-cancel';
      cancel.textContent = 'Отмена';
      cancel.addEventListener('click', closeGroupPrompt);
      actions.appendChild(ok);
      actions.appendChild(cancel);

      card.appendChild(title);
      card.appendChild(groupPromptInput);
      card.appendChild(colors);
      card.appendChild(actions);
      groupPromptEl.appendChild(card);
      groupPromptEl.addEventListener('click', (e) => {
        if (e.target === groupPromptEl) closeGroupPrompt();
      });
      groupPromptInput.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          closeGroupPrompt();
        } else if (e.key === 'Enter') {
          e.preventDefault();
          e.stopPropagation();
          submitGroupPrompt();
        }
      });
      document.documentElement.appendChild(groupPromptEl);
    }
    groupPromptEl.style.display = 'flex';
    groupPromptInput.value = '';
    groupPromptColor = 'blue';
    groupPromptEl.querySelectorAll('.kosb-group-color').forEach((b) => {
      b.classList.toggle('selected', b.dataset.color === 'blue');
    });
    groupPromptInput.focus();
  }

  function closeGroupPrompt() {
    if (groupPromptEl) groupPromptEl.style.display = 'none';
    if (document.activeElement === groupPromptInput && groupPromptInput) groupPromptInput.blur();
  }

  function submitGroupPrompt() {
    const title = groupPromptInput ? groupPromptInput.value.trim() : '';
    const color = groupPromptColor;
    closeGroupPrompt();
    sendToBackground({ type: 'kosb-group', action: 'create', title, color }, (res) => {
      if (res && res.ok) toast('Группа создана' + (title ? ': ' + title : ''));
      else toast('Не удалось создать группу');
    });
  }

  // ---------- Вкладки ----------
  function sendTab(action, payload) {
    sendToBackground({ type: 'kosb-tab', action, ...(payload || {}) }, (res) => {
      if (!res || !res.ok) toast('Команда вкладки недоступна');
    });
  }

  function sendZoom(action) {
    sendToBackground({ type: 'kosb-zoom', action }, (res) => {
      if (res && res.ok) toast('Масштаб: ' + Math.round(res.zoom * 100) + '%');
      else toast('Не удалось изменить масштаб');
    });
  }

  function openSettings() {
    sendToBackground({ type: 'kosb-open-page', page: 'settings' }, (res) => {
      if (!res || !res.ok) toast('Не удалось открыть настройки');
    });
  }

  function showBlockedStats() {
    sendToBackground({ type: 'kosb-stats' }, (res) => {
      if (res) {
        updatePrivacyChip(res);
        const extra = [];
        if (res.https) extra.push('HTTPS ' + res.https);
        if (res.referrer) extra.push('Referer ' + res.referrer);
        if (res.fingerprint) extra.push('антифингерпринт');
        toast('Заблокировано: ' + res.page + ' (сеть ' + res.network + ', блоков ' + res.cosmetic + ')' +
          (extra.length ? ' · ' + extra.join(', ') : ''));
      } else {
        toast('Скрыто блоков на странице: ' + cosmeticCount);
      }
    });
  }

  // ---------- Поиск по вкладкам (T / Ctrl+Shift+A) ----------
  function openTabSearch() {
    if (!tabSearchEl) {
      tabSearchEl = document.createElement('div');
      tabSearchEl.className = 'kosb-ui kosb-tabsearch';

      const card = document.createElement('div');
      card.className = 'kosb-tabsearch-card';

      tabSearchInput = document.createElement('input');
      tabSearchInput.type = 'text';
      tabSearchInput.className = 'kosb-tabsearch-input';
      tabSearchInput.placeholder = 'Поиск по вкладкам…';
      tabSearchInput.setAttribute('aria-label', 'Поиск по вкладкам');
      tabSearchInput.autocomplete = 'off';

      tabSearchList = document.createElement('div');
      tabSearchList.className = 'kosb-tabsearch-list';

      const foot = document.createElement('div');
      foot.className = 'kosb-tabsearch-foot';
      foot.textContent = '↑/↓ — выбор · Enter — перейти · Esc — закрыть';

      card.appendChild(tabSearchInput);
      card.appendChild(tabSearchList);
      card.appendChild(foot);
      tabSearchEl.appendChild(card);
      tabSearchEl.addEventListener('click', (e) => { if (e.target === tabSearchEl) closeTabSearch(); });
      document.documentElement.appendChild(tabSearchEl);

      tabSearchInput.addEventListener('input', () => {
        tabSearchIndex = 0;
        renderTabSearch();
      });
      tabSearchInput.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          closeTabSearch();
        } else if (e.key === 'ArrowDown') {
          e.preventDefault();
          e.stopPropagation();
          moveTabSelection(1);
        } else if (e.key === 'ArrowUp') {
          e.preventDefault();
          e.stopPropagation();
          moveTabSelection(-1);
        } else if (e.key === 'Enter') {
          e.preventDefault();
          e.stopPropagation();
          activateTabSelection();
        }
      });
    }

    tabSearchEl.style.display = 'flex';
    tabSearchInput.value = '';
    tabSearchIndex = 0;
    tabSearchTabs = [];
    tabSearchList.textContent = '';
    const loading = document.createElement('div');
    loading.className = 'kosb-tabsearch-empty';
    loading.textContent = 'Загрузка вкладок…';
    tabSearchList.appendChild(loading);
    tabSearchInput.focus();

    sendToBackground({ type: 'kosb-tabs' }, (res) => {
      if (!tabSearchEl || tabSearchEl.style.display === 'none') return;
      if (!res || !res.ok || !Array.isArray(res.tabs)) {
        tabSearchList.textContent = '';
        const err = document.createElement('div');
        err.className = 'kosb-tabsearch-empty';
        err.textContent = 'Не удалось получить список вкладок';
        tabSearchList.appendChild(err);
        return;
      }
      tabSearchTabs = res.tabs;
      tabSearchIndex = 0;
      renderTabSearch();
    });
  }

  function closeTabSearch() {
    if (tabSearchEl) tabSearchEl.style.display = 'none';
    if (document.activeElement === tabSearchInput && tabSearchInput) tabSearchInput.blur();
  }

  function filteredTabs() {
    const q = (tabSearchInput ? tabSearchInput.value : '').trim().toLowerCase();
    if (!q) return tabSearchTabs;
    return tabSearchTabs.filter((t) => {
      const title = (t.title || '').toLowerCase();
      const url = (t.url || '').toLowerCase();
      return title.includes(q) || url.includes(q);
    });
  }

  function renderTabSearch() {
    if (!tabSearchList) return;
    const list = filteredTabs();
    if (tabSearchIndex >= list.length) tabSearchIndex = Math.max(0, list.length - 1);
    tabSearchList.textContent = '';
    if (!list.length) {
      const empty = document.createElement('div');
      empty.className = 'kosb-tabsearch-empty';
      empty.textContent = 'Вкладки не найдены';
      tabSearchList.appendChild(empty);
      return;
    }
    list.forEach((tab, i) => {
      const item = document.createElement('button');
      item.type = 'button';
      item.className = 'kosb-tabsearch-item' + (i === tabSearchIndex ? ' kosb-tabsearch-selected' : '');

      const num = document.createElement('span');
      num.className = 'kosb-tabsearch-num';
      num.textContent = String(tab.index + 1);

      const title = document.createElement('span');
      title.className = 'kosb-tabsearch-title';
      title.textContent = tab.title || tab.url || 'Без названия';

      const url = document.createElement('span');
      url.className = 'kosb-tabsearch-url';
      url.textContent = tab.url || '';

      item.appendChild(num);
      item.appendChild(title);
      item.appendChild(url);
      if (tab.pinned) {
        const pinned = document.createElement('span');
        pinned.className = 'kosb-tabsearch-badge';
        pinned.textContent = 'закреплена';
        item.appendChild(pinned);
      }
      if (tab.group) {
        const group = document.createElement('span');
        group.className = 'kosb-tabsearch-badge kosb-tabsearch-group';
        group.textContent = tab.group.title || 'группа';
        item.appendChild(group);
      }
      if (tab.active) {
        const active = document.createElement('span');
        active.className = 'kosb-tabsearch-active';
        active.textContent = 'текущая';
        item.appendChild(active);
      }
      item.addEventListener('mouseenter', () => { tabSearchIndex = i; highlightTabSearch(); });
      item.addEventListener('click', () => { tabSearchIndex = i; activateTabSelection(); });
      tabSearchList.appendChild(item);
    });
    highlightTabSearch();
  }

  function highlightTabSearch() {
    if (!tabSearchList) return;
    const items = tabSearchList.querySelectorAll('.kosb-tabsearch-item');
    items.forEach((el, i) => el.classList.toggle('kosb-tabsearch-selected', i === tabSearchIndex));
    const selected = items[tabSearchIndex];
    if (selected && selected.scrollIntoView) selected.scrollIntoView({ block: 'nearest' });
  }

  function moveTabSelection(delta) {
    const list = filteredTabs();
    if (!list.length) return;
    tabSearchIndex = (tabSearchIndex + delta + list.length) % list.length;
    highlightTabSearch();
  }

  function activateTabSelection() {
    const list = filteredTabs();
    const tab = list[tabSearchIndex];
    if (!tab) return;
    closeTabSearch();
    sendToBackground({ type: 'kosb-tab', action: 'activate', tabId: tab.id }, (res) => {
      if (!res || !res.ok) toast('Не удалось перейти к вкладке');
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
    ['yy / yt', 'скопировать URL / заголовок страницы'],
    ['p / P', 'открыть URL из буфера (здесь / в новой вкладке)'],
    ['J / K', 'следующая / предыдущая вкладка'],
    ['g0 / g$', 'первая / последняя вкладка'],
    ['1…9', 'перейти к вкладке по номеру (9 — последняя)'],
    ['T / Ctrl+Shift+A', 'поиск по вкладкам'],
    ['V', 'вертикальные вкладки (боковая панель)'],
    ['\\', 'сплит-вью: две страницы рядом'],
    ['Ctrl+Shift+T', 'восстановить недавно закрытую вкладку'],
    ['Ctrl+Shift+G', 'сгруппировать текущую вкладку'],
    ['Ctrl+Shift+P', 'закрепить / открепить вкладку'],
    ['t / x', 'новая вкладка / закрыть текущую'],
    ['R', 'режим читалки'],
    ['D', 'тёмная тема для сайта'],
    ['S', 'включить / выключить щит на сайте'],
    ['I', 'режим «только текст» (скрыть картинки)'],
    ['+ / - / 0', 'масштаб страницы больше / меньше / сброс'],
    ['H / L', 'назад / вперёд по истории'],
    ['r', 'обновить страницу'],
    [',', 'настройки kOSb'],
    ['B', 'счётчик заблокированного на странице'],
    ['?', 'эта справка'],
    ['Esc', 'закрыть панель / отменить']
  ];

  function refreshHelpStats() {
    if (!helpStats) return;
    sendToBackground({ type: 'kosb-stats' }, (res) => {
      if (!helpStats) return;
      if (res) {
        updatePrivacyChip(res);
        const extra = [];
        if (res.https) extra.push('HTTPS-перенаправлений: ' + res.https);
        if (res.referrer) extra.push('Referer убрано: ' + res.referrer);
        if (res.fingerprint) extra.push('защита от фингерпринтинга: вкл');
        helpStats.textContent = 'На странице заблокировано: ' + res.page +
          ' (сеть: ' + res.network + ', скрыто блоков: ' + res.cosmetic + ')' +
          (extra.length ? ' · ' + extra.join(' · ') : '') +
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
      foot.textContent = 'Esc или ? — закрыть. Настройки — клавиша , или кнопка расширения. Приватность: HTTPS-only, DoH, cookie, фингерпринтинг — в разделе «Приватность».';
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

  // ---------- Применение настроек ----------
  function applySettings(next) {
    const prev = settings;
    settings = next;
    if (prev.adblock !== next.adblock) applyShieldState(true);
    if (prev.darkSites !== next.darkSites) applyDarkState(true);
    if (prev.fontSize !== next.fontSize) updateReaderFontSize();
    if (prev.showPrivacyCounter !== next.showPrivacyCounter) refreshPrivacyChip();
    if (!next.readerEnabled && readerOpen) closeReader();
  }

  // ---------- Обработка клавиш ----------
  document.addEventListener('keydown', (e) => {
    // Ctrl+Shift+A — поиск по вкладкам, Ctrl+, — настройки (работают и в полях ввода).
    if (e.ctrlKey && e.shiftKey && !e.altKey && (e.code === 'KeyA' || (e.key && e.key.toLowerCase() === 'a'))) {
      e.preventDefault();
      e.stopPropagation();
      openTabSearch();
      return;
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && (e.code === 'Comma' || e.key === ',')) {
      e.preventDefault();
      e.stopPropagation();
      openSettings();
      return;
    }
    // Ctrl+Shift+T — восстановить недавно закрытую вкладку.
    if (e.ctrlKey && e.shiftKey && !e.altKey && (e.code === 'KeyT' || (e.key && e.key.toLowerCase() === 't'))) {
      e.preventDefault();
      e.stopPropagation();
      sendToBackground({ type: 'kosb-reopen-closed' }, (res) => {
        if (res && res.ok) toast('Вкладка восстановлена');
        else toast('Недавно закрытых вкладок нет');
      });
      return;
    }
    // Ctrl+Shift+P — закрепить / открепить текущую вкладку.
    if (e.ctrlKey && e.shiftKey && !e.altKey && (e.code === 'KeyP' || (e.key && e.key.toLowerCase() === 'p'))) {
      e.preventDefault();
      e.stopPropagation();
      sendToBackground({ type: 'kosb-tab', action: 'toggle-pin' }, (res) => {
        if (res && res.ok) toast(res.pinned ? 'Вкладка закреплена' : 'Вкладка откреплена');
        else toast('Не удалось закрепить вкладку');
      });
      return;
    }
    // Ctrl+Shift+G — сгруппировать текущую вкладку.
    if (e.ctrlKey && e.shiftKey && !e.altKey && (e.code === 'KeyG' || (e.key && e.key.toLowerCase() === 'g'))) {
      e.preventDefault();
      e.stopPropagation();
      openGroupPrompt();
      return;
    }

    // Открытый поиск по вкладкам перехватывает навигацию, даже если фокус не в поле.
    // Если фокус в поле поиска, клавиши обрабатывает его собственный обработчик.
    if (tabSearchEl && tabSearchEl.style.display !== 'none' && e.target !== tabSearchInput) {
      if (e.key === 'Escape') { e.preventDefault(); closeTabSearch(); return; }
      if (e.key === 'ArrowDown') { e.preventDefault(); moveTabSelection(1); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); moveTabSelection(-1); return; }
      if (e.key === 'Enter') { e.preventDefault(); activateTabSelection(); return; }
    }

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

    // Вторая клавиша для yy / yt
    if (pendingY) {
      pendingY = false;
      if (key === 'y') { e.preventDefault(); copyText(location.href, 'URL скопирован'); return; }
      if (key === 't') { e.preventDefault(); copyText(document.title || location.href, 'Заголовок скопирован'); return; }
    }

    // Цифры 1–9: быстрый переход к вкладке (9 — последняя).
    if (key >= '1' && key <= '9') {
      e.preventDefault();
      sendTab('number', { number: Number(key) });
      return;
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
      case 'T': e.preventDefault(); openTabSearch(); break;
      case 'V':
        e.preventDefault();
        sendToBackground({ type: 'kosb-open-sidepanel' }, (res) => {
          if (res && res.ok) toast(res.mode === 'sidepanel' ? 'Вертикальные вкладки открыты' : 'Вкладки открыты на странице');
          else toast('Не удалось открыть вертикальные вкладки');
        });
        break;
      case '\\':
        e.preventDefault();
        if (!settings.splitView) {
          toast('Сплит-вью выключено в настройках (раздел «Вкладки»)');
          break;
        }
        sendToBackground({ type: 'kosb-split', mode: 'windows' }, (res) => {
          if (res && res.ok) toast('Сплит-вью: два окна рядом');
          else toast('Не удалось открыть сплит-вью');
        });
        break;
      case 'R': e.preventDefault(); toggleReader(); break;
      case 'D': {
        e.preventDefault();
        const next = !darkOn;
        siteDarkOverride = next;
        setDark(next, false, true);
        break;
      }
      case 'S': {
        e.preventDefault();
        if (!settings.adblock) { toast('Блокировка выключена в настройках'); break; }
        const next = !shieldOn;
        siteShieldOverride = next;
        applyShieldState(false);
        kosbLocalSet({ [SHIELD_KEY]: next });
        break;
      }
      case 'I': {
        e.preventDefault();
        const next = !textOnlyOn;
        applyTextOnly(next, false);
        kosbLocalSet({ [TEXTONLY_KEY]: next });
        break;
      }
      case '+':
      case '=': e.preventDefault(); sendZoom('in'); break;
      case '-':
      case '_': e.preventDefault(); sendZoom('out'); break;
      case '0': e.preventDefault(); sendZoom('reset'); break;
      case 'B': e.preventDefault(); showBlockedStats(); break;
      case ',': e.preventDefault(); openSettings(); break;
      case '?':
        e.preventDefault();
        if (helpEl && helpEl.style.display !== 'none') closeHelp();
        else openHelp();
        break;
      case 'Escape':
        if (readerOpen) closeReader();
        if (helpEl && helpEl.style.display !== 'none') closeHelp();
        if (groupPromptEl && groupPromptEl.style.display !== 'none') closeGroupPrompt();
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

  // Реакция на изменения настроек и переопределений для сайта.
  if (HAS_EXT && chrome.storage && chrome.storage.onChanged) {
    chrome.storage.onChanged.addListener((changes, area) => {
      if (changes[KOSB_SETTINGS_KEY]) {
        kosbSettingsGet().then(applySettings);
      }
      if (area === 'local') {
        if (changes[SHIELD_KEY]) {
          siteShieldOverride = typeof changes[SHIELD_KEY].newValue === 'boolean' ? changes[SHIELD_KEY].newValue : null;
          applyShieldState(true);
        }
        if (changes[DARK_KEY]) {
          siteDarkOverride = typeof changes[DARK_KEY].newValue === 'boolean' ? changes[DARK_KEY].newValue : null;
          applyDarkState(true);
        }
        if (changes[TEXTONLY_KEY]) {
          applyTextOnly(changes[TEXTONLY_KEY].newValue === true, true);
        }
      }
    });
  }

  // Команда из background (например, Alt+Shift+T — поиск по вкладкам).
  if (HAS_EXT && chrome.runtime && chrome.runtime.onMessage) {
    chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
      if (!msg || typeof msg.type !== 'string') return;
      if (msg.type === 'kosb-open-tab-search') {
        openTabSearch();
        if (sendResponse) sendResponse({ ok: true });
      } else if (msg.type === 'kosb-stats-update') {
        updatePrivacyChip(msg.stats);
        if (sendResponse) sendResponse({ ok: true });
      }
    });
  }

  // Восстанавливаем настройки и состояние сайта.
  async function init() {
    settings = await kosbSettingsGet();
    const local = await kosbLocalGet([SHIELD_KEY, DARK_KEY, TEXTONLY_KEY]);
    siteShieldOverride = typeof local[SHIELD_KEY] === 'boolean' ? local[SHIELD_KEY] : null;
    siteDarkOverride = typeof local[DARK_KEY] === 'boolean' ? local[DARK_KEY] : null;
    textOnlyOn = local[TEXTONLY_KEY] === true;
    applyShieldState(true);
    applyDarkState(true);
    applyTextOnly(textOnlyOn, true);
    refreshPrivacyChip();
  }
  init();

  // Пасхалка: открой консоль — увидишь это
  console.log('%c kOSb Shield & Keyboard v3.1 ', 'background:#d98b5f;color:#140b07;font-weight:bold;');
  console.log('j/k/d/u/gg/G/f/F/yy/yt/H/L/r + / n N o p P J K g0 g$ 1-9 T V \\ R D S I +/-/0 B , ?. Всё ещё кипяток.');
})();
