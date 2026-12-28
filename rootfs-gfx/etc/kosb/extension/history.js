/* ==========================================================================
   kOSb — страница истории посещений
   ========================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const searchEl = $('history-search');
  const listEl = $('history-list');
  const countEl = $('history-count');
  const clearBtn = $('clear-history');
  const toastEl = $('toast');

  let items = [];
  let timer = null;
  let toastTimer = null;

  function toast(text) {
    toastEl.textContent = text;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), 1800);
  }

  async function load(query) {
    if (typeof chrome === 'undefined' || !chrome.history) {
      countEl.textContent = 'API истории недоступно (откройте страницу как расширение)';
      listEl.textContent = '';
      return;
    }
    try {
      const results = await kosbCall(chrome.history, 'search', {
        text: query || '',
        maxResults: 300,
        startTime: 0
      });
      items = (results || [])
        .filter((r) => r && r.url)
        .sort((a, b) => (b.lastVisitTime || 0) - (a.lastVisitTime || 0));
      render();
    } catch (_) {
      countEl.textContent = 'Не удалось загрузить историю';
      listEl.textContent = '';
    }
  }

  function render() {
    listEl.textContent = '';
    countEl.textContent = items.length ? 'Найдено: ' + items.length : 'Ничего не найдено';
    if (!items.length) {
      const empty = document.createElement('div');
      empty.className = 'empty';
      empty.textContent = 'История пуста';
      listEl.appendChild(empty);
      return;
    }
    for (const item of items) {
      const row = document.createElement('div');
      row.className = 'list-item';

      const grow = document.createElement('div');
      grow.className = 'grow';

      const link = document.createElement('a');
      link.className = 'title';
      link.href = item.url;
      link.target = '_blank';
      link.rel = 'noopener';
      link.textContent = item.title || item.url;

      const sub = document.createElement('div');
      sub.className = 'sub';
      const parts = [item.url];
      if (item.lastVisitTime) parts.push(kosbFormatTime(item.lastVisitTime));
      if (item.visitCount) parts.push('посещений: ' + item.visitCount);
      sub.textContent = parts.join(' · ');

      grow.appendChild(link);
      grow.appendChild(sub);

      const del = document.createElement('button');
      del.type = 'button';
      del.className = 'icon';
      del.title = 'Удалить из истории';
      del.setAttribute('aria-label', 'Удалить из истории');
      del.textContent = '×';
      del.addEventListener('click', async () => {
        try {
          await kosbCall(chrome.history, 'deleteUrl', { url: item.url });
          await load(searchEl.value.trim());
          toast('Запись удалена');
        } catch (_) {
          toast('Не удалось удалить запись');
        }
      });

      row.appendChild(grow);
      row.appendChild(del);
      listEl.appendChild(row);
    }
  }

  searchEl.addEventListener('input', () => {
    clearTimeout(timer);
    timer = setTimeout(() => load(searchEl.value.trim()), 180);
  });

  clearBtn.addEventListener('click', async () => {
    if (!confirm('Очистить всю историю посещений?')) return;
    try {
      await kosbCall(chrome.history, 'deleteAll');
      await load(searchEl.value.trim());
      toast('История очищена');
    } catch (_) {
      toast('Не удалось очистить историю');
    }
  });

  load('');
})();
