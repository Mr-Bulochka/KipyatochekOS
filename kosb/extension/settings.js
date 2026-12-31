/* ==========================================================================
   kOSb — страница настроек
   ========================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const engineEl = $('engine');
  const adblockEl = $('adblock');
  const darkEl = $('dark-sites');
  const readerEl = $('reader-enabled');
  const fontSizeEl = $('font-size');
  const fontSizeValue = $('font-size-value');
  const fontSizePreview = $('font-size-preview');
  const domainForm = $('domain-form');
  const domainInput = $('domain-input');
  const domainError = $('domain-error');
  const domainList = $('domain-list');
  const resetBtn = $('reset');
  const toastEl = $('toast');
  const statsLine = $('stats-line');
  const rulesInfo = $('rules-info');

  // Приватность
  const httpsOnlyEl = $('https-only');
  const dohModeEl = $('doh-mode');
  const dohProviderEl = $('doh-provider');
  const dohTemplateEl = $('doh-template');
  const dohTemplateRow = $('doh-template-row');
  const dohProviderRow = $('doh-provider-row');
  const dohFlagsEl = $('doh-flags');
  const blockThirdPartyEl = $('block-third-party-cookies');
  const blockPermissionsEl = $('block-permissions');
  const fingerprintEl = $('fingerprint-protection');
  const siteOverridesEl = $('site-overrides');
  const blockReferrerEl = $('block-referrer');
  const clearOnExitEl = $('clear-on-exit');
  const clearNowBtn = $('clear-now');
  const showPrivacyCounterEl = $('show-privacy-counter');

  // Вкладки
  const verticalTabsEl = $('vertical-tabs');
  const splitViewEl = $('split-view');
  const openTabsBtn = $('open-tabs');
  const openSplitBtn = $('open-split');

  let settings = { ...KOSB_DEFAULTS };
  let toastTimer = null;

  function toast(text) {
    toastEl.textContent = text;
    toastEl.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toastEl.classList.remove('show'), 1800);
  }

  function renderEngines() {
    engineEl.textContent = '';
    for (const [id, info] of Object.entries(KOSB_ENGINES)) {
      const opt = document.createElement('option');
      opt.value = id;
      opt.textContent = info.name;
      engineEl.appendChild(opt);
    }
  }

  function renderDohProviders() {
    dohProviderEl.textContent = '';
    for (const [id, info] of Object.entries(KOSB_DOH_PROVIDERS)) {
      const opt = document.createElement('option');
      opt.value = id;
      opt.textContent = info.name;
      dohProviderEl.appendChild(opt);
    }
  }

  function updateFontLabel() {
    const value = Number(fontSizeEl.value) || KOSB_DEFAULTS.fontSize;
    fontSizeValue.textContent = String(value);
    fontSizePreview.style.fontSize = Math.max(14, Math.round(value * 1.2)) + 'px';
  }

  function updateDohUi() {
    const mode = dohModeEl.value;
    const provider = dohProviderEl.value;
    const custom = provider === 'custom';
    dohTemplateRow.hidden = !custom;
    dohProviderRow.style.opacity = mode === 'off' ? '.5' : '1';
    const flags = kosbDohFlags({ dohMode: mode, dohProvider: provider, dohTemplate: dohTemplateEl.value });
    dohFlagsEl.textContent = flags.length ? flags.join(' ') : 'DoH выключен';
  }

  function renderDomains() {
    domainList.textContent = '';
    if (!settings.customBlockDomains.length) {
      const empty = document.createElement('div');
      empty.className = 'empty';
      empty.textContent = 'Своих правил пока нет';
      domainList.appendChild(empty);
      return;
    }
    for (const domain of settings.customBlockDomains) {
      const row = document.createElement('div');
      row.className = 'list-item';

      const grow = document.createElement('div');
      grow.className = 'grow';
      const title = document.createElement('div');
      title.className = 'title';
      title.textContent = domain;
      grow.appendChild(title);

      const remove = document.createElement('button');
      remove.type = 'button';
      remove.className = 'icon';
      remove.title = 'Удалить правило';
      remove.setAttribute('aria-label', 'Удалить правило ' + domain);
      remove.textContent = '×';
      remove.addEventListener('click', async () => {
        const next = settings.customBlockDomains.filter((d) => d !== domain);
        await save({ customBlockDomains: next }, 'Домен удалён: ' + domain);
      });

      row.appendChild(grow);
      row.appendChild(remove);
      domainList.appendChild(row);
    }
  }

  async function renderSiteOverrides() {
    if (!siteOverridesEl) return;
    siteOverridesEl.textContent = '';
    let entries = [];
    try {
      if (typeof chrome !== 'undefined' && chrome.storage && chrome.storage.local) {
        const all = await kosbCall(chrome.storage.local, 'get', null);
        entries = Object.entries(all || {}).filter(([key, value]) =>
          (key.startsWith('kosb:shield:') || key.startsWith('kosb:fp:')) && value === false
        );
      }
    } catch (_) {}
    if (!entries.length) {
      const empty = document.createElement('div');
      empty.className = 'empty';
      empty.textContent = 'Исключений нет — для всех сайтов действуют общие настройки';
      siteOverridesEl.appendChild(empty);
      return;
    }
    entries.sort((a, b) => a[0].localeCompare(b[0]));
    for (const [key, ] of entries) {
      const isShield = key.startsWith('kosb:shield:');
      const host = key.slice(isShield ? 'kosb:shield:'.length : 'kosb:fp:'.length);
      const row = document.createElement('div');
      row.className = 'list-item';
      const grow = document.createElement('div');
      grow.className = 'grow';
      const title = document.createElement('div');
      title.className = 'title';
      title.textContent = host;
      const sub = document.createElement('div');
      sub.className = 'hint';
      sub.textContent = isShield ? 'Щит выключен для сайта' : 'Антифингерпринт выключен для сайта';
      grow.appendChild(title);
      grow.appendChild(sub);
      const reset = document.createElement('button');
      reset.type = 'button';
      reset.className = 'icon';
      reset.title = 'Вернуть общие настройки';
      reset.setAttribute('aria-label', 'Вернуть общие настройки для ' + host);
      reset.textContent = '×';
      reset.addEventListener('click', async () => {
        try {
          if (chrome.storage && chrome.storage.local) {
            await kosbCall(chrome.storage.local, 'remove', key);
          }
        } catch (_) {}
        renderSiteOverrides();
        toast('Сайт возвращён к общим настройкам: ' + host);
      });
      row.appendChild(grow);
      row.appendChild(reset);
      siteOverridesEl.appendChild(row);
    }
  }

  function render() {
    engineEl.value = settings.engine;
    adblockEl.checked = settings.adblock;
    darkEl.checked = settings.darkSites;
    readerEl.checked = settings.readerEnabled;
    fontSizeEl.value = String(settings.fontSize);
    updateFontLabel();

    httpsOnlyEl.checked = settings.httpsOnly;
    dohModeEl.value = settings.dohMode;
    dohProviderEl.value = settings.dohProvider;
    dohTemplateEl.value = settings.dohTemplate;
    blockThirdPartyEl.checked = settings.blockThirdPartyCookies;
    if (blockPermissionsEl) blockPermissionsEl.checked = settings.blockDangerousPermissions;
    fingerprintEl.checked = settings.fingerprintProtection;
    blockReferrerEl.checked = settings.blockReferrer;
    clearOnExitEl.checked = settings.clearOnExit;
    showPrivacyCounterEl.checked = settings.showPrivacyCounter;
    verticalTabsEl.checked = settings.verticalTabs;
    splitViewEl.checked = settings.splitView;
    updateDohUi();

    renderDomains();
  }

  async function applyFontSize(size) {
    try {
      if (typeof chrome !== 'undefined' && chrome.fontSettings && chrome.fontSettings.setDefaultFontSize) {
        await kosbCall(chrome.fontSettings, 'setDefaultFontSize', { pixelSize: size });
      }
    } catch (_) {}
  }

  async function save(patch, message) {
    settings = await kosbSettingsSet(patch);
    render();
    if (message) toast(message);
  }

  async function loadRulesInfo() {
    if (typeof chrome === 'undefined' || !chrome.runtime || !chrome.runtime.getURL) return;
    try {
      const [adsRes, trackersRes, httpsRes, referrerRes] = await Promise.all([
        fetch(chrome.runtime.getURL('rules/ads.json')),
        fetch(chrome.runtime.getURL('rules/trackers.json')),
        fetch(chrome.runtime.getURL('rules/https.json')),
        fetch(chrome.runtime.getURL('rules/referrer.json'))
      ]);
      const ads = await adsRes.json();
      const trackers = await trackersRes.json();
      const https = await httpsRes.json();
      const referrer = await referrerRes.json();
      rulesInfo.textContent = 'Встроенные списки: ' + ads.length + ' рекламных и ' +
        trackers.length + ' трекерных правил; HTTPS-only — ' + https.length +
        ', запрет Referer — ' + referrer.length + ' правил DNR.';
    } catch (_) {}
  }

  async function loadStats() {
    try {
      const res = await kosbLocalGet('kosb:total');
      const total = Number(res['kosb:total']) || 0;
      statsLine.textContent = 'Всего заблокировано запросов и блоков: ' + total;
    } catch (_) {
      statsLine.textContent = 'Всего заблокировано: 0';
    }
  }

  async function openTabsPanel() {
    try {
      if (typeof chrome !== 'undefined' && chrome.sidePanel && chrome.sidePanel.open) {
        const win = await kosbCall(chrome.windows, 'getCurrent', {});
        if (win && win.id != null) {
          const maybe = chrome.sidePanel.open({ windowId: win.id });
          if (maybe && typeof maybe.then === 'function') await maybe;
          toast('Панель вкладок открыта');
          return;
        }
      }
    } catch (_) {}
    try {
      await kosbCall(chrome.tabs, 'create', { url: chrome.runtime.getURL('tabs.html'), active: true });
      toast('Страница вкладок открыта');
    } catch (_) {
      toast('Не удалось открыть вкладки');
    }
  }

  async function openSplitPage() {
    try {
      await kosbCall(chrome.tabs, 'create', { url: chrome.runtime.getURL('split.html'), active: true });
      toast('Сплит-вью открыто');
    } catch (_) {
      toast('Не удалось открыть сплит-вью');
    }
  }

  engineEl.addEventListener('change', () => {
    save({ engine: engineEl.value }, 'Поисковик сохранён');
  });

  adblockEl.addEventListener('change', () => {
    save({ adblock: adblockEl.checked }, adblockEl.checked ? 'Блокировка включена' : 'Блокировка выключена');
  });

  darkEl.addEventListener('change', () => {
    save({ darkSites: darkEl.checked }, darkEl.checked ? 'Тёмная тема для сайтов включена' : 'Тёмная тема для сайтов выключена');
  });

  readerEl.addEventListener('change', () => {
    save({ readerEnabled: readerEl.checked }, readerEl.checked ? 'Читалка включена' : 'Читалка выключена');
  });

  fontSizeEl.addEventListener('input', updateFontLabel);
  fontSizeEl.addEventListener('change', async () => {
    const size = Number(fontSizeEl.value) || KOSB_DEFAULTS.fontSize;
    await save({ fontSize: size }, 'Размер шрифта: ' + size + ' px');
    await applyFontSize(size);
  });

  httpsOnlyEl.addEventListener('change', () => {
    save({ httpsOnly: httpsOnlyEl.checked }, httpsOnlyEl.checked ? 'HTTPS-only включён' : 'HTTPS-only выключен');
  });

  dohModeEl.addEventListener('change', () => {
    save({ dohMode: dohModeEl.value }, 'DoH: ' + dohModeEl.value);
  });

  dohProviderEl.addEventListener('change', () => {
    save({ dohProvider: dohProviderEl.value }, 'DoH-сервер сохранён');
  });

  dohTemplateEl.addEventListener('input', updateDohUi);
  dohTemplateEl.addEventListener('change', () => {
    save({ dohTemplate: dohTemplateEl.value }, 'DoH-шаблон сохранён');
  });

  blockThirdPartyEl.addEventListener('change', () => {
    save({ blockThirdPartyCookies: blockThirdPartyEl.checked },
      blockThirdPartyEl.checked ? 'Сторонние cookie заблокированы' : 'Сторонние cookie разрешены');
  });

  if (blockPermissionsEl) {
    blockPermissionsEl.addEventListener('change', () => {
      save({ blockDangerousPermissions: blockPermissionsEl.checked },
        blockPermissionsEl.checked ? 'Опасные разрешения заблокированы' : 'Опасные разрешения разрешены по запросу');
    });
  }

  fingerprintEl.addEventListener('change', () => {
    save({ fingerprintProtection: fingerprintEl.checked },
      fingerprintEl.checked ? 'Защита от фингерпринтинга включена' : 'Защита от фингерпринтинга выключена');
  });

  blockReferrerEl.addEventListener('change', () => {
    save({ blockReferrer: blockReferrerEl.checked },
      blockReferrerEl.checked ? 'Запрет Referer включён' : 'Запрет Referer выключен');
  });

  clearOnExitEl.addEventListener('change', () => {
    save({ clearOnExit: clearOnExitEl.checked },
      clearOnExitEl.checked ? 'Данные будут очищаться при выходе' : 'Очистка при выходе выключена');
  });

  showPrivacyCounterEl.addEventListener('change', () => {
    save({ showPrivacyCounter: showPrivacyCounterEl.checked },
      showPrivacyCounterEl.checked ? 'Счётчик приватности включён' : 'Счётчик приватности выключен');
  });

  verticalTabsEl.addEventListener('change', () => {
    save({ verticalTabs: verticalTabsEl.checked },
      verticalTabsEl.checked ? 'Вертикальные вкладки включены' : 'Вертикальные вкладки выключены');
  });

  splitViewEl.addEventListener('change', () => {
    save({ splitView: splitViewEl.checked },
      splitViewEl.checked ? 'Сплит-вью включено' : 'Сплит-вью выключено');
  });

  clearNowBtn.addEventListener('click', async () => {
    if (!confirm('Очистить кэш, cookie, историю, localStorage и IndexedDB? Настройки kOSb не тронутся.')) return;
    try {
      const res = await new Promise((resolve) => {
        chrome.runtime.sendMessage({ type: 'kosb-clear-data' }, (r) => {
          if (chrome.runtime.lastError) resolve({ ok: false });
          else resolve(r || { ok: false });
        });
      });
      if (res && res.ok) {
        toast('Данные браузера очищены');
        loadStats();
      } else {
        toast('Не удалось очистить данные');
      }
    } catch (_) {
      toast('Не удалось очистить данные');
    }
  });

  openTabsBtn.addEventListener('click', openTabsPanel);
  openSplitBtn.addEventListener('click', openSplitPage);

  domainForm.addEventListener('submit', async (e) => {
    e.preventDefault();
    domainError.textContent = '';
    const domain = kosbNormalizeDomain(domainInput.value);
    if (!domain) {
      domainError.textContent = 'Нужен домен вида example.com (без https:// и пути)';
      domainInput.focus();
      return;
    }
    if (settings.customBlockDomains.includes(domain)) {
      domainError.textContent = 'Такой домен уже есть в списке';
      domainInput.focus();
      return;
    }
    await save({ customBlockDomains: [...settings.customBlockDomains, domain] }, 'Домен добавлен: ' + domain);
    domainInput.value = '';
  });

  domainInput.addEventListener('input', () => { domainError.textContent = ''; });

  resetBtn.addEventListener('click', async () => {
    if (!confirm('Сбросить настройки kOSb? Свои домены и настройки сайтов будут удалены.')) return;
    settings = await kosbSettingsSet({ ...KOSB_DEFAULTS, customBlockDomains: [] });
    try {
      if (typeof chrome !== 'undefined' && chrome.storage && chrome.storage.local) {
        const all = await kosbCall(chrome.storage.local, 'get', null);
        const keys = Object.keys(all || {}).filter((k) =>
          k.startsWith('kosb:shield:') || k.startsWith('kosb:fp:') ||
          k.startsWith('kosb:dark:') || k.startsWith('kosb:textonly:')
        );
        if (keys.length) await kosbCall(chrome.storage.local, 'remove', keys);
      }
    } catch (_) {}
    await applyFontSize(settings.fontSize);
    render();
    renderSiteOverrides();
    toast('Настройки сброшены');
  });

  if (typeof chrome !== 'undefined' && chrome.storage && chrome.storage.onChanged) {
    chrome.storage.onChanged.addListener((changes, area) => {
      if (area !== 'local' && area !== 'sync') return;
      if (changes[KOSB_SETTINGS_KEY]) {
        kosbSettingsGet().then((next) => {
          settings = next;
          render();
        });
      }
      if (changes['kosb:total']) loadStats();
      const keys = Object.keys(changes || {});
      if (keys.some((k) => k.startsWith('kosb:shield:') || k.startsWith('kosb:fp:'))) renderSiteOverrides();
    });
  }

  async function init() {
    renderEngines();
    renderDohProviders();
    settings = await kosbSettingsGet();
    render();
    applyFontSize(settings.fontSize);
    loadRulesInfo();
    loadStats();
    renderSiteOverrides();
  }

  init();
})();
