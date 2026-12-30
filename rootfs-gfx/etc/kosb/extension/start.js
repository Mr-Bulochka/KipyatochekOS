/* ==========================================================================
   kOSb — логика стартовой страницы
   ==========================================================================
   Работает в двух режимах:
   - как страница расширения (chrome-extension://<id>/start.html): настройки
     берутся из chrome.storage, плитки — из «Панели закладок» chrome.bookmarks;
   - как обычный файл file:///.../start.html: настройки и плитки хранятся
     в localStorage (запасной вариант, если расширение не загружено).
   ========================================================================== */
(() => {
  'use strict';

  const HAS_EXT = typeof chrome !== 'undefined' && chrome.runtime && chrome.runtime.id;
  const HAS_BOOKMARKS = HAS_EXT && !!chrome.bookmarks;
  const TILES_KEY = 'kosb:tiles:v1';

  let settings = { ...KOSB_DEFAULTS };
  let currentEngine = settings.engine;
  let tiles = [];
  let bookmarkMode = false;
  let suggestions = [];
  let suggestIndex = -1;
  let suggestTimer = null;
  let suggestSeq = 0;

  // ---------- DOM ----------
  const enginesEl = document.getElementById('engines');
  const engineButtons = [...enginesEl.querySelectorAll('.engine')];
  const form = document.getElementById('search-form');
  const q = document.getElementById('q');
  const suggestEl = document.getElementById('suggest');
  const tilesEl = document.getElementById('tiles');
  const addForm = document.getElementById('add-form');
  const addName = document.getElementById('add-name');
  const addUrl = document.getElementById('add-url');
  const addError = document.getElementById('add-error');
  const addCancel = document.getElementById('add-cancel');
  const privacyLine = document.getElementById('privacy-line');

  // ---------- Локальные плитки (запасной режим file://) ----------
  function loadLocalTiles() {
    try {
      const raw = localStorage.getItem(TILES_KEY);
      if (raw === null) return KOSB_DEFAULT_TILES.map((t) => ({ ...t, glyph: glyphFor(t.name) }));
      const parsed = JSON.parse(raw);
      if (!Array.isArray(parsed)) return KOSB_DEFAULT_TILES.map((t) => ({ ...t, glyph: glyphFor(t.name) }));
      const result = [];
      for (const item of parsed) {
        if (!item || typeof item.name !== 'string' || typeof item.url !== 'string') continue;
        const url = kosbNormalizeUrl(item.url);
        if (!url) continue;
        const name = item.name.trim().slice(0, 40) || url;
        result.push({
          name,
          url,
          glyph: typeof item.glyph === 'string' && item.glyph ? item.glyph.slice(0, 2) : glyphFor(name)
        });
        if (result.length >= 24) break;
      }
      return result;
    } catch (_) {
      return KOSB_DEFAULT_TILES.map((t) => ({ ...t, glyph: glyphFor(t.name) }));
    }
  }

  function saveLocalTiles() {
    try { localStorage.setItem(TILES_KEY, JSON.stringify(tiles)); } catch (_) {}
  }

  function glyphFor(name) {
    const clean = (name || '').trim();
    return clean ? clean[0].toUpperCase() : '•';
  }

  // ---------- Плитки из закладок или localStorage ----------
  async function loadTiles() {
    if (HAS_BOOKMARKS) {
      try {
        await kosbEnsureDefaultBookmarks();
        const children = await kosbCall(chrome.bookmarks, 'getChildren', '1');
        bookmarkMode = true;
        tiles = (children || [])
          .filter((c) => c.url)
          .map((c) => ({
            id: c.id,
            name: c.title || c.url,
            url: c.url,
            glyph: glyphFor(c.title || c.url)
          }));
        return;
      } catch (_) {
        bookmarkMode = false;
      }
    }
    bookmarkMode = false;
    tiles = loadLocalTiles();
  }

  function toggleAddForm(show) {
    addForm.hidden = !show;
    addError.textContent = '';
    if (show) {
      addName.value = '';
      addUrl.value = '';
      addName.focus();
    }
  }

  function renderTiles() {
    tilesEl.textContent = '';
    tiles.forEach((tile, index) => {
      const wrap = document.createElement('div');
      wrap.className = 'tile-wrap';

      const a = document.createElement('a');
      a.className = 'tile';
      a.href = tile.url;
      a.title = tile.url;

      const glyph = document.createElement('b');
      glyph.textContent = tile.glyph || glyphFor(tile.name);
      const name = document.createElement('span');
      name.textContent = tile.name;

      a.appendChild(glyph);
      a.appendChild(name);

      const remove = document.createElement('button');
      remove.type = 'button';
      remove.className = 'tile-remove';
      remove.title = 'Убрать закладку';
      remove.setAttribute('aria-label', 'Убрать закладку ' + tile.name);
      remove.textContent = '×';
      remove.addEventListener('click', async (e) => {
        e.preventDefault();
        e.stopPropagation();
        if (bookmarkMode && tile.id) {
          try {
            await kosbCall(chrome.bookmarks, 'remove', tile.id);
            await loadTiles();
            renderTiles();
          } catch (_) {}
        } else {
          tiles.splice(index, 1);
          saveLocalTiles();
          renderTiles();
        }
      });

      wrap.appendChild(a);
      wrap.appendChild(remove);
      tilesEl.appendChild(wrap);
    });

    const add = document.createElement('button');
    add.type = 'button';
    add.className = 'tile tile-add';
    add.title = 'Добавить закладку';
    const addGlyph = document.createElement('b');
    addGlyph.textContent = '+';
    const addLabel = document.createElement('span');
    addLabel.textContent = 'Добавить';
    add.appendChild(addGlyph);
    add.appendChild(addLabel);
    add.addEventListener('click', () => toggleAddForm(addForm.hidden));
    tilesEl.appendChild(add);
  }

  addForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    const url = kosbNormalizeUrl(addUrl.value);
    if (!url) {
      addError.textContent = 'Нужен адрес вида https://example.com';
      addUrl.focus();
      return;
    }
    let name = addName.value.trim().slice(0, 40);
    if (!name) {
      try { name = new URL(url).hostname.replace(/^www\./, ''); } catch (_) { name = url; }
    }
    if (bookmarkMode) {
      try {
        await kosbCall(chrome.bookmarks, 'create', { parentId: '1', title: name, url });
        await loadTiles();
        renderTiles();
        toggleAddForm(false);
      } catch (_) {
        addError.textContent = 'Не удалось добавить закладку';
      }
      return;
    }
    tiles.push({ name, url, glyph: glyphFor(name) });
    saveLocalTiles();
    renderTiles();
    toggleAddForm(false);
  });

  addCancel.addEventListener('click', () => toggleAddForm(false));
  addUrl.addEventListener('input', () => { addError.textContent = ''; });

  // ---------- Поисковик ----------
  function setEngine(id, persist) {
    if (!KOSB_ENGINES[id]) id = KOSB_DEFAULTS.engine;
    currentEngine = id;
    engineButtons.forEach((btn) => {
      const active = btn.dataset.engine === id;
      btn.classList.toggle('active', active);
      btn.setAttribute('aria-pressed', active ? 'true' : 'false');
    });
    if (persist) {
      kosbSettingsSet({ engine: id }).then((next) => { settings = next; });
    }
  }

  engineButtons.forEach((btn) => {
    btn.addEventListener('click', () => setEngine(btn.dataset.engine, true));
  });

  // ---------- Адрес или поисковый запрос ----------
  function openValue(value) {
    const v = (value || '').trim();
    if (!v) return;
    if (kosbLooksLikeUrl(v)) {
      const url = kosbNormalizeUrl(v);
      if (url) { location.href = url; return; }
      if (/^(file:\/\/|about:)/i.test(v)) { location.href = v; return; }
    }
    const engine = KOSB_ENGINES[currentEngine] || KOSB_ENGINES.ddg;
    location.href = engine.url + encodeURIComponent(v);
  }

  // ---------- Омнибокс: подсказки из истории, закладок и плиток ----------
  function hideSuggest() {
    suggestions = [];
    suggestIndex = -1;
    suggestEl.hidden = true;
    suggestEl.textContent = '';
    q.setAttribute('aria-expanded', 'false');
  }

  function renderSuggest() {
    suggestEl.textContent = '';
    if (!suggestions.length) {
      hideSuggest();
      return;
    }
    suggestEl.hidden = false;
    q.setAttribute('aria-expanded', 'true');
    suggestions.forEach((item, index) => {
      const row = document.createElement('button');
      row.type = 'button';
      row.className = 'suggest-item' + (index === suggestIndex ? ' active' : '');
      row.setAttribute('role', 'option');
      row.setAttribute('aria-selected', index === suggestIndex ? 'true' : 'false');

      const badge = document.createElement('span');
      badge.className = 'suggest-type suggest-type-' + item.type;
      badge.textContent = item.type === 'history' ? 'история'
        : item.type === 'bookmark' ? 'закладка'
        : item.type === 'tile' ? 'плитка' : 'поиск';

      const title = document.createElement('span');
      title.className = 'suggest-title';
      title.textContent = item.title;

      const url = document.createElement('span');
      url.className = 'suggest-url';
      url.textContent = item.url;

      row.appendChild(badge);
      row.appendChild(title);
      row.appendChild(url);
      row.addEventListener('mousedown', (e) => e.preventDefault());
      row.addEventListener('mouseenter', () => {
        suggestIndex = index;
        renderSuggest();
      });
      row.addEventListener('click', () => openSuggestion(item));
      suggestEl.appendChild(row);
    });
  }

  function openSuggestion(item) {
    if (!item) return;
    hideSuggest();
    location.href = item.url;
  }

  async function loadSuggestions(query) {
    const seq = ++suggestSeq;
    const text = (query || '').trim();
    if (!text || !settings.omniboxSuggestions) {
      hideSuggest();
      return;
    }
    const engine = KOSB_ENGINES[currentEngine] || KOSB_ENGINES.ddg;
    const items = [{
      type: 'search',
      title: 'Искать: ' + text,
      url: engine.url + encodeURIComponent(text)
    }];

    if (HAS_EXT && chrome.history) {
      try {
        const hist = await kosbCall(chrome.history, 'search', { text, maxResults: 6, startTime: 0 });
        for (const h of hist || []) {
          if (h && h.url && /^https?:/i.test(h.url)) {
            items.push({ type: 'history', title: h.title || h.url, url: h.url });
          }
        }
      } catch (_) {}
    }
    if (HAS_BOOKMARKS) {
      try {
        const bms = await kosbCall(chrome.bookmarks, 'search', text);
        for (const b of (bms || []).slice(0, 6)) {
          if (b && b.url && /^https?:/i.test(b.url)) {
            items.push({ type: 'bookmark', title: b.title || b.url, url: b.url });
          }
        }
      } catch (_) {}
    }
    const lower = text.toLowerCase();
    for (const tile of tiles) {
      if ((tile.name || '').toLowerCase().includes(lower) || (tile.url || '').toLowerCase().includes(lower)) {
        items.push({ type: 'tile', title: tile.name, url: tile.url });
      }
    }

    const seen = new Set();
    const unique = [];
    for (const item of items) {
      if (seen.has(item.url)) continue;
      seen.add(item.url);
      unique.push(item);
      if (unique.length >= 10) break;
    }
    if (seq !== suggestSeq) return;
    suggestions = unique;
    suggestIndex = -1;
    renderSuggest();
  }

  q.addEventListener('input', () => {
    clearTimeout(suggestTimer);
    suggestTimer = setTimeout(() => loadSuggestions(q.value), 120);
  });

  q.addEventListener('keydown', (e) => {
    if (suggestEl.hidden || !suggestions.length) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      suggestIndex = (suggestIndex + 1) % suggestions.length;
      renderSuggest();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      suggestIndex = suggestIndex <= 0 ? suggestions.length - 1 : suggestIndex - 1;
      renderSuggest();
    } else if (e.key === 'Enter') {
      if (suggestIndex >= 0 && suggestions[suggestIndex]) {
        e.preventDefault();
        openSuggestion(suggestions[suggestIndex]);
      } else {
        hideSuggest();
      }
    } else if (e.key === 'Escape') {
      e.preventDefault();
      hideSuggest();
    }
  });

  q.addEventListener('blur', () => {
    setTimeout(() => {
      if (document.activeElement !== q) hideSuggest();
    }, 120);
  });

  form.addEventListener('submit', (e) => {
    e.preventDefault();
    hideSuggest();
    openValue(q.value);
  });

  // ---------- Горячие клавиши стартовой страницы ----------
  document.addEventListener('keydown', (e) => {
    const target = e.target;
    const tag = target && target.tagName ? target.tagName.toLowerCase() : '';
    const editable = tag === 'input' || tag === 'textarea' || tag === 'select' || (target && target.isContentEditable);

    if (e.key === '/' && !editable && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      q.focus();
      q.select();
    } else if (e.key === 'Escape') {
      if (!addForm.hidden) toggleAddForm(false);
      else if (target === q) q.blur();
    }
  });

  // ---------- Строка приватности на стартовой ----------
  async function loadPrivacyLine() {
    if (!privacyLine) return;
    try {
      const res = await kosbLocalGet('kosb:total');
      const total = Number(res['kosb:total']) || 0;
      privacyLine.textContent = total > 0 ? 'Заблокировано: ' + total : '';
    } catch (_) {
      privacyLine.textContent = '';
    }
  }

  // ---------- Реакция на изменения настроек и закладок ----------
  if (HAS_EXT && chrome.storage && chrome.storage.onChanged) {
    chrome.storage.onChanged.addListener((changes, area) => {
      if (area !== 'local' && area !== 'sync') return;
      if (changes[KOSB_SETTINGS_KEY]) {
        kosbSettingsGet().then((next) => {
          settings = next;
          setEngine(settings.engine, false);
        });
      }
      if (changes['kosb:total']) loadPrivacyLine();
    });
  }

  if (HAS_BOOKMARKS && chrome.bookmarks.onCreated) {
    const reload = () => { loadTiles().then(renderTiles); };
    chrome.bookmarks.onCreated.addListener(reload);
    chrome.bookmarks.onRemoved.addListener(reload);
    chrome.bookmarks.onChanged.addListener(reload);
  }

  async function init() {
    settings = await kosbSettingsGet();
    setEngine(settings.engine, false);
    await loadTiles();
    renderTiles();
    loadPrivacyLine();
  }

  init();
})();
