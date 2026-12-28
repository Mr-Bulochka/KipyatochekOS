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

  function updateFontLabel() {
    const value = Number(fontSizeEl.value) || KOSB_DEFAULTS.fontSize;
    fontSizeValue.textContent = String(value);
    fontSizePreview.style.fontSize = Math.max(14, Math.round(value * 1.2)) + 'px';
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

  function render() {
    engineEl.value = settings.engine;
    adblockEl.checked = settings.adblock;
    darkEl.checked = settings.darkSites;
    readerEl.checked = settings.readerEnabled;
    fontSizeEl.value = String(settings.fontSize);
    updateFontLabel();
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
      const [adsRes, trackersRes] = await Promise.all([
        fetch(chrome.runtime.getURL('rules/ads.json')),
        fetch(chrome.runtime.getURL('rules/trackers.json'))
      ]);
      const ads = await adsRes.json();
      const trackers = await trackersRes.json();
      rulesInfo.textContent = 'Встроенные списки: ' + ads.length + ' рекламных и ' +
        trackers.length + ' трекерных правил. Сетевые правила и скрытие рекламных блоков.';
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
          k.startsWith('kosb:shield:') || k.startsWith('kosb:dark:') || k.startsWith('kosb:textonly:')
        );
        if (keys.length) await kosbCall(chrome.storage.local, 'remove', keys);
      }
    } catch (_) {}
    await applyFontSize(settings.fontSize);
    render();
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
    });
  }

  async function init() {
    renderEngines();
    settings = await kosbSettingsGet();
    render();
    applyFontSize(settings.fontSize);
    loadRulesInfo();
    loadStats();
  }

  init();
})();
