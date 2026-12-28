/* ==========================================================================
   kOSb — менеджер закладок
   ========================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const form = $('bookmark-form');
  const nameEl = $('bookmark-name');
  const urlEl = $('bookmark-url');
  const folderEl = $('bookmark-folder');
  const errorEl = $('bookmark-error');
  const listEl = $('bookmark-list');
  const toastEl = $('toast');

  const FOLDER_NAMES = {
    '1': 'Панель закладок',
    '2': 'Другие закладки',
    '3': 'Мобильные закладки'
  };

  let toastTimer = null;

  function toast(text) {
    toastEl.textContent = text;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), 1800);
  }

  async function load() {
    if (typeof chrome === 'undefined' || !chrome.bookmarks) {
      listEl.textContent = 'API закладок недоступно (откройте страницу как расширение)';
      return;
    }
    try {
      await kosbEnsureDefaultBookmarks();
      const tree = await kosbCall(chrome.bookmarks, 'getTree');
      const rows = [];
      const walk = (node, path) => {
        if (!node) return;
        if (node.url) {
          rows.push({ id: node.id, title: node.title || node.url, url: node.url, path });
          return;
        }
        const folderName = FOLDER_NAMES[node.id] || node.title;
        const nextPath = folderName ? [...path, folderName] : path;
        for (const child of node.children || []) walk(child, nextPath);
      };
      for (const root of tree || []) walk(root, []);
      render(rows);
    } catch (_) {
      listEl.textContent = 'Не удалось загрузить закладки';
    }
  }

  function render(rows) {
    listEl.textContent = '';
    if (!rows.length) {
      const empty = document.createElement('div');
      empty.className = 'empty';
      empty.textContent = 'Закладок пока нет';
      listEl.appendChild(empty);
      return;
    }
    for (const bm of rows) {
      const row = document.createElement('div');
      row.className = 'list-item';

      const grow = document.createElement('div');
      grow.className = 'grow';

      const link = document.createElement('a');
      link.className = 'title';
      link.href = bm.url;
      link.target = '_blank';
      link.rel = 'noopener';
      link.textContent = bm.title;

      const sub = document.createElement('div');
      sub.className = 'sub';
      sub.textContent = bm.url + (bm.path.length ? ' · ' + bm.path.join(' / ') : '');

      grow.appendChild(link);
      grow.appendChild(sub);

      const del = document.createElement('button');
      del.type = 'button';
      del.className = 'icon';
      del.title = 'Удалить закладку';
      del.setAttribute('aria-label', 'Удалить закладку ' + bm.title);
      del.textContent = '×';
      del.addEventListener('click', async () => {
        try {
          await kosbCall(chrome.bookmarks, 'remove', bm.id);
          await load();
          toast('Закладка удалена');
        } catch (_) {
          toast('Не удалось удалить закладку');
        }
      });

      row.appendChild(grow);
      row.appendChild(del);
      listEl.appendChild(row);
    }
  }

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    errorEl.textContent = '';
    const url = kosbNormalizeUrl(urlEl.value);
    if (!url) {
      errorEl.textContent = 'Нужен адрес вида https://example.com';
      urlEl.focus();
      return;
    }
    let title = nameEl.value.trim().slice(0, 80);
    if (!title) {
      try { title = new URL(url).hostname.replace(/^www\./, ''); } catch (_) { title = url; }
    }
    try {
      await kosbCall(chrome.bookmarks, 'create', {
        parentId: folderEl.value,
        title,
        url
      });
      nameEl.value = '';
      urlEl.value = '';
      await load();
      toast('Закладка добавлена');
    } catch (_) {
      errorEl.textContent = 'Не удалось добавить закладку';
    }
  });

  urlEl.addEventListener('input', () => { errorEl.textContent = ''; });

  if (typeof chrome !== 'undefined' && chrome.bookmarks && chrome.bookmarks.onCreated) {
    chrome.bookmarks.onCreated.addListener(load);
    chrome.bookmarks.onRemoved.addListener(load);
    chrome.bookmarks.onChanged.addListener(load);
  }

  load();
})();
