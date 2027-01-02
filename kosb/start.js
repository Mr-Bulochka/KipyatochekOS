/* kOSb — логика локальной стартовой страницы (file://) */
(() => {
  'use strict';

  const ENGINES = {
    ddg: 'https://duckduckgo.com/?q=',
    google: 'https://www.google.com/search?q=',
    yandex: 'https://yandex.ru/search/?text=',
    brave: 'https://search.brave.com/search?q=',
    wiki: 'https://ru.wikipedia.org/w/index.php?search='
  };
  const DEFAULT_TILES = [
    { name: 'GitHub', url: 'https://github.com/' },
    { name: 'Arch Wiki', url: 'https://wiki.archlinux.org/' },
    { name: 'Omarchy', url: 'https://omarchy.org/' },
    { name: 'DuckDuckGo', url: 'https://duckduckgo.com/' },
    { name: 'Хабр', url: 'https://habr.com/' },
    { name: 'YouTube', url: 'https://www.youtube.com/' }
  ];
  const TILES_KEY = 'kosb:tiles:v1';
  const ENGINE_KEY = 'kosb:engine:v1';

  const form = document.getElementById('search-form');
  const q = document.getElementById('q');
  const enginesEl = document.getElementById('engines');
  const engineButtons = [...enginesEl.querySelectorAll('.engine')];
  const tilesEl = document.getElementById('tiles');
  const addToggle = document.getElementById('add-toggle');
  const addForm = document.getElementById('add-form');
  const addName = document.getElementById('add-name');
  const addUrl = document.getElementById('add-url');
  const addCancel = document.getElementById('add-cancel');
  const addError = document.getElementById('add-error');

  let currentEngine = 'ddg';
  let tiles = [];

  function loadEngine() {
    try {
      const saved = localStorage.getItem(ENGINE_KEY);
      if (saved && Object.prototype.hasOwnProperty.call(ENGINES, saved)) {
        currentEngine = saved;
      }
    } catch (_) {}
    renderEngines();
  }

  function renderEngines() {
    engineButtons.forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.engine === currentEngine);
    });
  }

  function normalizeUrl(raw) {
    const value = (raw || '').trim();
    if (!value) return null;
    if (/^(https?:|file:)/i.test(value)) {
      try {
        const u = new URL(value);
        if (u.protocol === 'http:' || u.protocol === 'https:' || u.protocol === 'file:') {
          return u.href;
        }
      } catch (_) {
        return null;
      }
      return null;
    }
    if (/\s/.test(value)) return null;
    if (/^[a-z0-9.-]+\.[a-z]{2,}(:\d+)?(\/.*)?$/i.test(value)) {
      try {
        return new URL('https://' + value).href;
      } catch (_) {
        return null;
      }
    }
    return null;
  }

  function glyphFor(name) {
    const clean = (name || '').trim();
    return clean ? clean[0].toUpperCase() : '•';
  }

  function loadTiles() {
    try {
      const raw = localStorage.getItem(TILES_KEY);
      if (raw === null) return DEFAULT_TILES.map((t) => ({ ...t }));
      const parsed = JSON.parse(raw);
      if (!Array.isArray(parsed)) return DEFAULT_TILES.map((t) => ({ ...t }));
      const result = [];
      for (const item of parsed) {
        if (!item || typeof item.name !== 'string' || typeof item.url !== 'string') continue;
        const url = normalizeUrl(item.url);
        if (!url) continue;
        const name = item.name.trim().slice(0, 40) || url;
        result.push({ name, url });
        if (result.length >= 16) break;
      }
      return result;
    } catch (_) {
      return DEFAULT_TILES.map((t) => ({ ...t }));
    }
  }

  function saveTiles() {
    try {
      localStorage.setItem(TILES_KEY, JSON.stringify(tiles));
    } catch (_) {}
  }

  function renderTiles() {
    tilesEl.textContent = '';
    tiles.forEach((tile, index) => {
      const a = document.createElement('a');
      a.className = 'tile';
      a.href = tile.url;
      a.title = tile.url;

      const glyph = document.createElement('b');
      glyph.className = 'glyph';
      glyph.textContent = glyphFor(tile.name);
      a.appendChild(glyph);

      const name = document.createElement('span');
      name.className = 'name';
      name.textContent = tile.name;
      a.appendChild(name);

      const remove = document.createElement('button');
      remove.type = 'button';
      remove.className = 'remove';
      remove.textContent = '×';
      remove.title = 'Убрать ссылку';
      remove.setAttribute('aria-label', 'Убрать ссылку ' + tile.name);
      remove.addEventListener('click', (ev) => {
        ev.preventDefault();
        ev.stopPropagation();
        tiles.splice(index, 1);
        saveTiles();
        renderTiles();
      });
      a.appendChild(remove);

      tilesEl.appendChild(a);
    });
  }

  function showAddForm(show) {
    addForm.hidden = !show;
    addError.textContent = '';
    if (show) {
      addName.value = '';
      addUrl.value = '';
      addName.focus();
    }
  }

  engineButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const engine = btn.dataset.engine;
      if (!Object.prototype.hasOwnProperty.call(ENGINES, engine)) return;
      currentEngine = engine;
      try {
        localStorage.setItem(ENGINE_KEY, engine);
      } catch (_) {}
      renderEngines();
      q.focus();
    });
  });

  form.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const value = q.value.trim();
    if (!value) return;
    const direct = normalizeUrl(value);
    if (direct) {
      window.location.href = direct;
      return;
    }
    const base = ENGINES[currentEngine] || ENGINES.ddg;
    window.location.href = base + encodeURIComponent(value);
  });

  addToggle.addEventListener('click', () => showAddForm(addForm.hidden));
  addCancel.addEventListener('click', () => showAddForm(false));
  addForm.addEventListener('submit', (ev) => {
    ev.preventDefault();
    const url = normalizeUrl(addUrl.value);
    if (!url) {
      addError.textContent = 'Нужен адрес http://, https:// или домен вроде example.com';
      addUrl.focus();
      return;
    }
    const name = addName.value.trim().slice(0, 40) || new URL(url).hostname.replace(/^www\./, '');
    if (tiles.length >= 16) {
      addError.textContent = 'Слишком много ссылок (максимум 16)';
      return;
    }
    tiles.push({ name, url });
    saveTiles();
    renderTiles();
    showAddForm(false);
  });

  document.addEventListener('keydown', (ev) => {
    if (ev.key === '/' && document.activeElement !== q && !/^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName)) {
      ev.preventDefault();
      q.focus();
      q.select();
    } else if (ev.key === 'Escape') {
      if (!addForm.hidden) {
        showAddForm(false);
      } else if (document.activeElement === q) {
        q.blur();
      }
    }
  });

  loadEngine();
  tiles = loadTiles();
  renderTiles();
})();
