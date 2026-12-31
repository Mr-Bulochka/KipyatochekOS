/* ==========================================================================
   kOSb — вертикальные вкладки (боковая панель и страница tabs.html)
   ==========================================================================
   Показывает вкладки по группам, закреплённые, недавно закрытые; умеет
   переключать, закрывать, закреплять, группировать и открывать сплит-вью.
   ========================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const countEl = $('sp-count');
  const tabsEl = $('sp-tabs');
  const recentEl = $('sp-recent');
  const searchEl = $('sp-search');
  const statsEl = $('sp-stats');
  const hostEl = $('sp-host');
  const pageStatsEl = $('sp-page-stats');
  const shieldToggle = $('sp-shield-toggle');
  const fpToggle = $('sp-fp-toggle');
  const groupNameEl = $('sp-group-name');
  const groupColorEl = $('sp-group-color');
  const toastEl = $('toast');

  let tabs = [];
  let groups = [];
  let recent = [];
  let selected = new Set();
  let filter = '';
  let settings = { ...KOSB_DEFAULTS };
  let totalBlocked = 0;
  let toastTimer = null;
  let reloadTimer = null;
  let activeHost = '';

  function toast(text) {
    toastEl.textContent = text;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), 1800);
  }

  function sendMsg(msg) {
    return new Promise((resolve) => {
      try {
        chrome.runtime.sendMessage(msg, (res) => {
          if (chrome.runtime.lastError) resolve(null);
          else resolve(res);
        });
      } catch (_) {
        resolve(null);
      }
    });
  }

  function hostOf(url) {
    try {
      const u = new URL(url);
      if (u.protocol === 'chrome-extension:') return 'kOSb';
      return u.hostname.replace(/^www\./, '') || u.protocol.replace(':', '');
    } catch (_) {
      return url || '';
    }
  }

  function siteHostOf(url) {
    try {
      const u = new URL(url);
      if (u.protocol !== 'http:' && u.protocol !== 'https:') return '';
      return u.hostname.toLowerCase();
    } catch (_) {
      return '';
    }
  }

  function matchesFilter(tab) {
    if (!filter) return true;
    const title = (tab.title || '').toLowerCase();
    const url = (tab.url || '').toLowerCase();
    return title.includes(filter) || url.includes(filter);
  }

  function makeFavicon(tab) {
    const wrap = document.createElement('span');
    wrap.className = 'sp-favicon';
    if (tab.favIconUrl && /^(https?:|data:image\/)/i.test(tab.favIconUrl)) {
      const img = document.createElement('img');
      img.src = tab.favIconUrl;
      img.alt = '';
      img.addEventListener('error', () => {
        img.remove();
        wrap.textContent = (tab.title || hostOf(tab.url) || '?').trim().charAt(0).toUpperCase() || '•';
      });
      wrap.appendChild(img);
    } else {
      wrap.textContent = (tab.title || hostOf(tab.url) || '?').trim().charAt(0).toUpperCase() || '•';
    }
    return wrap;
  }

  function renderTab(tab) {
    const row = document.createElement('div');
    row.className = 'sp-tab' + (tab.active ? ' active' : '') + (tab.pinned ? ' pinned' : '');
    row.dataset.tabId = String(tab.id);

    const check = document.createElement('input');
    check.type = 'checkbox';
    check.className = 'sp-check';
    check.checked = selected.has(tab.id);
    check.title = 'Отметить для группы';
    check.setAttribute('aria-label', 'Отметить вкладку ' + (tab.title || tab.url));
    check.addEventListener('click', (e) => e.stopPropagation());
    check.addEventListener('change', () => {
      if (check.checked) selected.add(tab.id);
      else selected.delete(tab.id);
    });

    const main = document.createElement('div');
    main.className = 'sp-tab-main';
    const title = document.createElement('div');
    title.className = 'sp-tab-title';
    title.textContent = tab.title || tab.url || 'Без названия';
    title.title = tab.title || tab.url || '';
    const url = document.createElement('div');
    url.className = 'sp-tab-url';
    url.textContent = hostOf(tab.url);
    url.title = tab.url || '';
    main.appendChild(title);
    main.appendChild(url);

    const pin = document.createElement('button');
    pin.type = 'button';
    pin.className = 'sp-icon sp-pin' + (tab.pinned ? ' on' : '');
    pin.textContent = tab.pinned ? '★' : '☆';
    pin.title = tab.pinned ? 'Открепить вкладку' : 'Закрепить вкладку';
    pin.setAttribute('aria-label', pin.title);
    pin.addEventListener('click', async (e) => {
      e.stopPropagation();
      const res = await sendMsg({ type: 'kosb-tab', action: 'toggle-pin', tabId: tab.id });
      if (res && res.ok) toast(res.pinned ? 'Вкладка закреплена' : 'Вкладка откреплена');
      reloadSoon();
    });

    const close = document.createElement('button');
    close.type = 'button';
    close.className = 'sp-icon sp-close';
    close.textContent = '×';
    close.title = 'Закрыть вкладку';
    close.setAttribute('aria-label', 'Закрыть вкладку');
    close.addEventListener('click', async (e) => {
      e.stopPropagation();
      await sendMsg({ type: 'kosb-tab', action: 'close', tabId: tab.id });
      reloadSoon();
    });

    row.appendChild(check);
    row.appendChild(makeFavicon(tab));
    row.appendChild(main);
    row.appendChild(pin);
    row.appendChild(close);

    row.addEventListener('click', async (e) => {
      if (e.target.closest('button, input')) return;
      await sendMsg({ type: 'kosb-tab', action: 'activate', tabId: tab.id });
      reloadSoon();
    });
    row.addEventListener('auxclick', async (e) => {
      if (e.button !== 1) return;
      e.preventDefault();
      await sendMsg({ type: 'kosb-tab', action: 'close', tabId: tab.id });
      reloadSoon();
    });
    return row;
  }

  function renderGroupHead(group, groupTabs) {
    const head = document.createElement('div');
    head.className = 'sp-group-head';

    const toggle = document.createElement('button');
    toggle.type = 'button';
    toggle.className = 'sp-group-toggle';
    toggle.textContent = group.collapsed ? '▸' : '▾';
    toggle.title = group.collapsed ? 'Развернуть группу' : 'Свернуть группу';
    toggle.setAttribute('aria-label', toggle.title);
    toggle.addEventListener('click', async () => {
      await sendMsg({ type: 'kosb-group', action: 'update', groupId: group.id, collapsed: !group.collapsed });
      reloadSoon();
    });

    const dot = document.createElement('span');
    dot.className = 'sp-group-dot sp-color-' + (group.color || 'grey');

    const name = document.createElement('span');
    name.className = 'sp-group-name';
    name.textContent = group.title || 'Группа';
    name.title = group.title || 'Группа';

    const count = document.createElement('span');
    count.className = 'sp-group-count';
    count.textContent = String(groupTabs.length);

    const add = document.createElement('button');
    add.type = 'button';
    add.className = 'sp-icon sp-group-add';
    add.textContent = '+';
    add.title = 'Добавить отмеченные вкладки в группу';
    add.setAttribute('aria-label', add.title);
    add.addEventListener('click', async () => {
      if (!selected.size) {
        toast('Отметьте вкладки галочками');
        return;
      }
      const res = await sendMsg({ type: 'kosb-group', action: 'add', groupId: group.id, tabIds: [...selected] });
      if (res && res.ok) {
        toast('Вкладки добавлены в группу');
        selected.clear();
      }
      reloadSoon();
    });

    const ungroup = document.createElement('button');
    ungroup.type = 'button';
    ungroup.className = 'sp-icon sp-group-ungroup';
    ungroup.textContent = '×';
    ungroup.title = 'Разгруппировать';
    ungroup.setAttribute('aria-label', ungroup.title);
    ungroup.addEventListener('click', async () => {
      await sendMsg({ type: 'kosb-group', action: 'ungroup', groupId: group.id });
      toast('Группа расформирована');
      reloadSoon();
    });

    head.appendChild(toggle);
    head.appendChild(dot);
    head.appendChild(name);
    head.appendChild(count);
    head.appendChild(add);
    head.appendChild(ungroup);
    return head;
  }

  function renderTabs() {
    tabsEl.textContent = '';
    const filtered = tabs.filter(matchesFilter);
    countEl.textContent = filtered.length === tabs.length
      ? String(tabs.length)
      : filtered.length + '/' + tabs.length;

    if (!filtered.length) {
      const empty = document.createElement('div');
      empty.className = 'sp-empty';
      empty.textContent = tabs.length ? 'Вкладки не найдены' : 'Вкладок нет';
      tabsEl.appendChild(empty);
      return;
    }

    // Собираем полный список групп (включая те, что есть только у вкладок).
    const groupMap = new Map();
    for (const g of groups) groupMap.set(g.id, { ...g });
    for (const t of tabs) {
      if (t.group && !groupMap.has(t.group.id)) groupMap.set(t.group.id, { ...t.group });
    }
    const groupOrder = [...groupMap.values()].sort((a, b) => {
      const ai = Math.min(...tabs.filter((t) => t.groupId === a.id).map((t) => t.index), 9999);
      const bi = Math.min(...tabs.filter((t) => t.groupId === b.id).map((t) => t.index), 9999);
      return ai - bi;
    });

    // Закреплённые вне групп.
    const pinned = filtered.filter((t) => t.pinned && !t.group);
    if (pinned.length) {
      const title = document.createElement('div');
      title.className = 'sp-section-label';
      title.textContent = 'Закреплённые';
      tabsEl.appendChild(title);
      pinned.forEach((t) => tabsEl.appendChild(renderTab(t)));
    }

    // Группы.
    for (const group of groupOrder) {
      const groupTabs = filtered.filter((t) => t.groupId === group.id);
      if (!groupTabs.length) continue;
      tabsEl.appendChild(renderGroupHead(group, groupTabs));
      if (!group.collapsed || filter) {
        groupTabs.forEach((t) => tabsEl.appendChild(renderTab(t)));
      }
    }

    // Обычные вкладки вне групп.
    const loose = filtered.filter((t) => !t.pinned && !t.group);
    if (loose.length) {
      if (pinned.length || groupOrder.length) {
        const title = document.createElement('div');
        title.className = 'sp-section-label';
        title.textContent = 'Остальные';
        tabsEl.appendChild(title);
      }
      loose.forEach((t) => tabsEl.appendChild(renderTab(t)));
    }
  }

  function renderRecent() {
    recentEl.textContent = '';
    if (!recent.length) {
      const empty = document.createElement('div');
      empty.className = 'sp-empty';
      empty.textContent = 'Нет недавно закрытых вкладок';
      recentEl.appendChild(empty);
      return;
    }
    for (const item of recent) {
      const row = document.createElement('div');
      row.className = 'sp-recent-item';

      const badge = document.createElement('span');
      badge.className = 'sp-recent-type';
      badge.textContent = item.type === 'window' ? 'окно' : 'вкладка';

      const main = document.createElement('div');
      main.className = 'sp-tab-main';
      const title = document.createElement('div');
      title.className = 'sp-tab-title';
      title.textContent = item.title || item.url || 'Без названия';
      const url = document.createElement('div');
      url.className = 'sp-tab-url';
      url.textContent = hostOf(item.url);
      main.appendChild(title);
      main.appendChild(url);

      const restore = document.createElement('button');
      restore.type = 'button';
      restore.className = 'sp-link';
      restore.textContent = 'Вернуть';
      restore.addEventListener('click', async (e) => {
        e.stopPropagation();
        const res = await sendMsg({ type: 'kosb-reopen-closed', sessionId: item.sessionId });
        if (res && res.ok) toast('Вкладка восстановлена');
        else toast('Не удалось восстановить');
        reloadSoon();
      });

      row.appendChild(badge);
      row.appendChild(main);
      row.appendChild(restore);
      row.addEventListener('click', async () => {
        const res = await sendMsg({ type: 'kosb-reopen-closed', sessionId: item.sessionId });
        if (res && res.ok) toast('Вкладка восстановлена');
        reloadSoon();
      });
      recentEl.appendChild(row);
    }
  }

  function renderStats() {
    const parts = ['Щит: ' + totalBlocked];
    if (settings.httpsOnly) parts.push('HTTPS-only');
    if (settings.blockThirdPartyCookies) parts.push('без 3P-cookie');
    if (settings.fingerprintProtection) parts.push('антифингерпринт');
    if (settings.blockDangerousPermissions) parts.push('без опасных разрешений');
    statsEl.textContent = parts.join(' · ');
  }

  async function loadProtection() {
    let tab = null;
    try {
      const list = await new Promise((resolve) => {
        try {
          chrome.tabs.query({ active: true, lastFocusedWindow: true }, (res) => resolve(res || []));
        } catch (_) {
          resolve([]);
        }
      });
      tab = list[0] || null;
    } catch (_) {
      tab = null;
    }
    activeHost = tab ? siteHostOf(tab.url) : '';
    if (hostEl) hostEl.textContent = activeHost || (tab ? hostOf(tab.url) : '—');
    if (!activeHost) {
      if (shieldToggle) { shieldToggle.checked = false; shieldToggle.disabled = true; }
      if (fpToggle) { fpToggle.checked = false; fpToggle.disabled = true; }
      if (pageStatsEl) pageStatsEl.textContent = '';
      return;
    }
    const shieldKey = 'kosb:shield:' + activeHost;
    const fpKey = 'kosb:fp:' + activeHost;
    const local = await kosbLocalGet([shieldKey, fpKey]);
    const siteShieldOn = local[shieldKey] !== false;
    const siteFpOn = local[fpKey] !== false;
    if (shieldToggle) {
      shieldToggle.checked = settings.adblock ? siteShieldOn : false;
      shieldToggle.disabled = !settings.adblock;
    }
    if (fpToggle) {
      fpToggle.checked = settings.fingerprintProtection ? siteFpOn : false;
      fpToggle.disabled = !settings.fingerprintProtection;
    }
    if (pageStatsEl) {
      if (tab && tab.id != null) {
        const res = await sendMsg({ type: 'kosb-stats', tabId: tab.id });
        if (res) {
          const parts = ['сеть ' + (res.network || 0), 'блоки ' + (res.cosmetic || 0)];
          if (res.https) parts.push('HTTPS ' + res.https);
          if (res.referrer) parts.push('Referer ' + res.referrer);
          if (res.fingerprint) parts.push('FP');
          pageStatsEl.textContent = parts.join(' · ');
        }
      } else {
        pageStatsEl.textContent = '';
      }
    }
  }

  function render() {
    renderTabs();
    renderRecent();
    renderStats();
  }

  async function loadAll() {
    const [res, rec, local, nextSettings] = await Promise.all([
      sendMsg({ type: 'kosb-tabs' }),
      sendMsg({ type: 'kosb-recently-closed' }),
      kosbLocalGet('kosb:total'),
      kosbSettingsGet()
    ]);
    if (res && res.ok) {
      tabs = res.tabs || [];
      groups = res.groups || [];
    }
    recent = rec && rec.ok ? (rec.items || []) : [];
    totalBlocked = Number(local && local['kosb:total']) || 0;
    settings = nextSettings;
    // Убираем из выбора вкладки, которых уже нет.
    const alive = new Set(tabs.map((t) => t.id));
    for (const id of [...selected]) if (!alive.has(id)) selected.delete(id);
    render();
    await loadProtection();
  }

  function reloadSoon() {
    if (reloadTimer) return;
    reloadTimer = setTimeout(() => {
      reloadTimer = null;
      loadAll();
    }, 150);
  }

  // ---------- Кнопки ----------
  $('sp-new').addEventListener('click', async () => {
    await sendMsg({ type: 'kosb-tab', action: 'new' });
    reloadSoon();
  });

  $('sp-refresh').addEventListener('click', () => loadAll());

  if (shieldToggle) {
    shieldToggle.addEventListener('change', async () => {
      if (!activeHost) return;
      const on = shieldToggle.checked;
      await kosbLocalSet({ ['kosb:shield:' + activeHost]: on });
      toast(on ? 'Щит включён для ' + activeHost : 'Щит выключен для ' + activeHost);
      reloadSoon();
    });
  }

  if (fpToggle) {
    fpToggle.addEventListener('change', async () => {
      if (!activeHost) return;
      const on = fpToggle.checked;
      await kosbLocalSet({ ['kosb:fp:' + activeHost]: on });
      toast(on ? 'Антифингерпринт включён для ' + activeHost : 'Антифингерпринт выключен для ' + activeHost);
      reloadSoon();
    });
  }

  searchEl.addEventListener('input', () => {
    filter = searchEl.value.trim().toLowerCase();
    renderTabs();
  });

  $('sp-split-windows').addEventListener('click', async () => {
    const res = await sendMsg({ type: 'kosb-split', mode: 'windows' });
    toast(res && res.ok ? 'Сплит-вью: два окна рядом' : 'Не удалось открыть сплит-вью');
  });

  $('sp-split-iframe').addEventListener('click', async () => {
    const res = await sendMsg({ type: 'kosb-split', mode: 'iframe' });
    toast(res && res.ok ? 'Сплит-вью: iframe' : 'Не удалось открыть сплит-вью');
  });

  $('sp-group-create').addEventListener('click', async () => {
    const title = groupNameEl.value.trim();
    const color = groupColorEl.value;
    const tabIds = [...selected];
    const res = await sendMsg({ type: 'kosb-group', action: 'create', title, color, tabIds });
    if (res && res.ok) {
      toast('Группа создана' + (title ? ': ' + title : ''));
      selected.clear();
      groupNameEl.value = '';
    } else {
      toast('Не удалось создать группу');
    }
    reloadSoon();
  });

  $('sp-reopen').addEventListener('click', async () => {
    const res = await sendMsg({ type: 'kosb-reopen-closed' });
    if (res && res.ok) toast('Вкладка восстановлена');
    else toast('Недавно закрытых вкладок нет');
    reloadSoon();
  });

  // ---------- Автообновление ----------
  if (chrome.tabs) {
    for (const ev of ['onCreated', 'onRemoved', 'onUpdated', 'onActivated', 'onMoved', 'onAttached', 'onDetached']) {
      if (chrome.tabs[ev]) chrome.tabs[ev].addListener(reloadSoon);
    }
  }
  if (chrome.tabGroups) {
    for (const ev of ['onCreated', 'onUpdated', 'onRemoved', 'onMoved']) {
      if (chrome.tabGroups[ev]) chrome.tabGroups[ev].addListener(reloadSoon);
    }
  }
  if (chrome.windows && chrome.windows.onFocusChanged) {
    chrome.windows.onFocusChanged.addListener(reloadSoon);
  }
  if (chrome.storage && chrome.storage.onChanged) {
    chrome.storage.onChanged.addListener((changes, area) => {
      if (area !== 'local' && area !== 'sync') return;
      const keys = Object.keys(changes || {});
      if (changes[KOSB_SETTINGS_KEY] || changes['kosb:total'] ||
          keys.some((k) => k.startsWith('kosb:shield:') || k.startsWith('kosb:fp:'))) {
        reloadSoon();
      }
    });
  }

  // ---------- Клавиши ----------
  document.addEventListener('keydown', (e) => {
    const target = e.target;
    const tag = target && target.tagName ? target.tagName.toLowerCase() : '';
    const editable = tag === 'input' || tag === 'textarea' || tag === 'select' || (target && target.isContentEditable);
    if (e.key === '/' && !editable && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      searchEl.focus();
      searchEl.select();
    } else if (e.key === 'Escape' && target === searchEl) {
      searchEl.value = '';
      filter = '';
      renderTabs();
      searchEl.blur();
    }
  });

  loadAll();
})();
