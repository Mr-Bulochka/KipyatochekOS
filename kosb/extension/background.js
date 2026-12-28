/* ==========================================================================
   kOSb Shield — фоновый service worker расширения
   ==========================================================================
   Отвечает за:
   - подсчёт заблокированных сетевых запросов (событие onRuleMatchedDebug);
   - подсчёт скрытых рекламных блоков (его присылает content.js);
   - цифру на значке расширения (сколько заблокировано на текущей вкладке);
   - применение настроек: вкл/выкл статических списков, свои домены
     (динамические правила declarativeNetRequest), размер шрифта;
   - команды вкладок: переключение, переход по номеру, поиск по вкладкам;
   - масштаб страницы, открытие страниц расширения;
   - стандартные закладки при первом запуске.

   Списки блокировки лежат в rules/ads.json и rules/trackers.json.
   ========================================================================== */

importScripts('shared.js');

const tabNetwork = new Map();   // tabId -> сколько сетевых запросов заблокировано
const tabCosmetic = new Map();  // tabId -> сколько рекламных блоков скрыто
let totalBlocked = 0;           // всего заблокировано (хранится в storage.local)
let saveTimer = null;
let refreshTimer = null;

const CUSTOM_RULE_BASE = 10000;
const BLOCK_RESOURCE_TYPES = [
  'sub_frame', 'stylesheet', 'script', 'image', 'font', 'object',
  'xmlhttprequest', 'ping', 'csp_report', 'media', 'websocket', 'other'
];

// Загружаем накопленный счётчик, чтобы он не обнулялся после перезапуска браузера.
try {
  chrome.storage.local.get(['kosb:total'], (res) => {
    if (chrome.runtime.lastError) return;
    const saved = Number(res && res['kosb:total']) || 0;
    totalBlocked = Math.max(totalBlocked, saved);
  });
} catch (_) { /* storage может быть недоступен — не страшно */ }

function saveTotalSoon() {
  if (saveTimer) return;
  saveTimer = setTimeout(() => {
    saveTimer = null;
    try { chrome.storage.local.set({ 'kosb:total': totalBlocked }); } catch (_) {}
  }, 1000);
}

function pageCount(tabId) {
  return (tabNetwork.get(tabId) || 0) + (tabCosmetic.get(tabId) || 0);
}

// Значок расширения показывает число заблокированного на конкретной вкладке.
function updateBadge(tabId) {
  if (tabId == null || tabId < 0) return;
  const count = pageCount(tabId);
  const text = count > 999 ? '999+' : (count > 0 ? String(count) : '');
  try {
    chrome.action.setBadgeText({ tabId, text });
    chrome.action.setBadgeBackgroundColor({ tabId, color: '#d98b5f' });
    if (chrome.action.setBadgeTextColor) {
      chrome.action.setBadgeTextColor({ tabId, color: '#140b07' });
    }
  } catch (_) {}
}

// onRuleMatchedDebug доступен только для распакованного расширения
// (kOSb загружает расширение через --load-extension, так что работает).
if (chrome.declarativeNetRequest && chrome.declarativeNetRequest.onRuleMatchedDebug) {
  chrome.declarativeNetRequest.onRuleMatchedDebug.addListener((info) => {
    const tabId = info && info.request ? info.request.tabId : -1;
    if (tabId == null || tabId < 0) return;
    tabNetwork.set(tabId, (tabNetwork.get(tabId) || 0) + 1);
    totalBlocked++;
    saveTotalSoon();
    updateBadge(tabId);
  });
}

// ---------- Применение настроек ----------
async function applySettings(settings) {
  // 1. Статические списки рекламы и трекеров.
  try {
    if (settings.adblock) {
      await kosbCall(chrome.declarativeNetRequest, 'updateEnabledRulesets', {
        enableRulesetIds: ['ads', 'trackers']
      });
    } else {
      await kosbCall(chrome.declarativeNetRequest, 'updateEnabledRulesets', {
        disableRulesetIds: ['ads', 'trackers']
      });
    }
  } catch (_) {}

  // 2. Свои домены — динамические правила (id начиная с 10000).
  try {
    const existing = await kosbCall(chrome.declarativeNetRequest, 'getDynamicRules');
    const removeRuleIds = (existing || []).map((r) => r.id);
    const addRules = [];
    if (settings.adblock) {
      settings.customBlockDomains.forEach((domain, i) => {
        addRules.push({
          id: CUSTOM_RULE_BASE + i,
          priority: 1,
          action: { type: 'block' },
          condition: {
            requestDomains: [domain],
            resourceTypes: BLOCK_RESOURCE_TYPES
          }
        });
      });
    }
    await kosbCall(chrome.declarativeNetRequest, 'updateDynamicRules', { removeRuleIds, addRules });
  } catch (_) {}

  // 3. Размер шрифта по умолчанию для страниц.
  try {
    if (chrome.fontSettings && chrome.fontSettings.setDefaultFontSize) {
      await kosbCall(chrome.fontSettings, 'setDefaultFontSize', { pixelSize: settings.fontSize });
    }
  } catch (_) {}

  // 4. Если блокировка выключена — обнуляем счётчики на значках.
  if (!settings.adblock) {
    tabNetwork.clear();
    tabCosmetic.clear();
    try {
      const tabs = await kosbCall(chrome.tabs, 'query', {});
      for (const tab of tabs || []) updateBadge(tab.id);
    } catch (_) {}
  }
}

async function refreshSettings() {
  const settings = await kosbSettingsGet();
  await applySettings(settings);
  return settings;
}

function scheduleRefresh() {
  if (refreshTimer) return;
  refreshTimer = setTimeout(() => {
    refreshTimer = null;
    refreshSettings();
  }, 100);
}

if (chrome.storage && chrome.storage.onChanged) {
  chrome.storage.onChanged.addListener((changes, area) => {
    if (area !== 'local' && area !== 'sync') return;
    if (changes[KOSB_SETTINGS_KEY]) scheduleRefresh();
  });
}

// ---------- Страницы расширения ----------
async function openPage(page) {
  const pages = {
    settings: 'settings.html',
    history: 'history.html',
    bookmarks: 'bookmarks.html',
    start: 'start.html'
  };
  const file = pages[page] || pages.settings;
  await kosbCall(chrome.tabs, 'create', { url: chrome.runtime.getURL(file), active: true });
}

// ---------- Команды вкладок ----------
async function handleTabCommand(action, tabId, payload) {
  if (action === 'new') {
    await kosbCall(chrome.tabs, 'create', { active: true });
    return { ok: true };
  }
  if (action === 'close') {
    if (tabId != null && tabId >= 0) await kosbCall(chrome.tabs, 'remove', tabId);
    return { ok: true };
  }
  if (action === 'activate') {
    const targetId = Number(payload && payload.tabId);
    if (!targetId) return { ok: false };
    try {
      const tab = await kosbCall(chrome.tabs, 'get', targetId);
      if (!tab) return { ok: false };
      await kosbCall(chrome.tabs, 'update', targetId, { active: true });
      if (tab.windowId != null) await kosbCall(chrome.windows, 'update', tab.windowId, { focused: true });
      return { ok: true };
    } catch (_) {
      return { ok: false };
    }
  }

  const tabs = await kosbCall(chrome.tabs, 'query', { currentWindow: true });
  const sorted = (tabs || []).slice().sort((a, b) => a.index - b.index);

  if (action === 'number') {
    const n = Number(payload && payload.number);
    if (!Number.isInteger(n) || n < 1 || n > 9) return { ok: false };
    const target = n === 9 ? sorted[sorted.length - 1] : sorted[n - 1];
    if (!target) return { ok: false };
    await kosbCall(chrome.tabs, 'update', target.id, { active: true });
    return { ok: true };
  }

  const idx = sorted.findIndex((t) => t.id === tabId);
  if (idx < 0) return { ok: false };

  let target = null;
  if (action === 'next') target = sorted[(idx + 1) % sorted.length];
  else if (action === 'prev') target = sorted[(idx - 1 + sorted.length) % sorted.length];
  else if (action === 'first') target = sorted[0];
  else if (action === 'last') target = sorted[sorted.length - 1];
  if (!target) return { ok: false };

  await kosbCall(chrome.tabs, 'update', target.id, { active: true });
  return { ok: true };
}

// Список вкладок для поиска (сначала текущее окно, потом остальные).
async function listTabs(senderTabId) {
  const all = await kosbCall(chrome.tabs, 'query', {});
  const senderTab = (all || []).find((t) => t.id === senderTabId);
  const currentWindowId = senderTab ? senderTab.windowId : null;
  return (all || [])
    .slice()
    .sort((a, b) => {
      const aw = a.windowId === currentWindowId ? 0 : 1;
      const bw = b.windowId === currentWindowId ? 0 : 1;
      if (aw !== bw) return aw - bw;
      if (a.windowId !== b.windowId) return a.windowId - b.windowId;
      return a.index - b.index;
    })
    .map((t) => ({
      id: t.id,
      index: t.index,
      windowId: t.windowId,
      title: t.title || '',
      url: t.url || '',
      active: !!t.active,
      currentWindow: t.windowId === currentWindowId
    }));
}

// ---------- Масштаб страницы ----------
async function handleZoom(tabId, action) {
  if (tabId == null || tabId < 0) return { ok: false };
  try {
    const current = await kosbCall(chrome.tabs, 'getZoom', tabId);
    let next = current;
    if (action === 'in') next = Math.min(5, Math.round((current + 0.1) * 100) / 100);
    else if (action === 'out') next = Math.max(0.25, Math.round((current - 0.1) * 100) / 100);
    else if (action === 'reset') next = 1;
    await kosbCall(chrome.tabs, 'setZoom', tabId, next);
    return { ok: true, zoom: next };
  } catch (_) {
    return { ok: false };
  }
}

// ---------- Сообщения от content.js ----------
chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (!msg || typeof msg.type !== 'string') return;
  const tabId = sender && sender.tab ? sender.tab.id : -1;

  if (msg.type === 'kosb-cosmetic') {
    if (tabId >= 0) {
      const count = Math.max(0, Number(msg.count) || 0);
      const prev = tabCosmetic.get(tabId) || 0;
      if (count > prev) {
        totalBlocked += count - prev;
        saveTotalSoon();
      }
      tabCosmetic.set(tabId, count);
      updateBadge(tabId);
    }
    sendResponse({ ok: true });
    return;
  }

  if (msg.type === 'kosb-stats') {
    sendResponse({
      page: tabId >= 0 ? pageCount(tabId) : 0,
      network: tabId >= 0 ? (tabNetwork.get(tabId) || 0) : 0,
      cosmetic: tabId >= 0 ? (tabCosmetic.get(tabId) || 0) : 0,
      total: totalBlocked
    });
    return;
  }

  if (msg.type === 'kosb-tab') {
    handleTabCommand(msg.action, tabId, msg).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true; // ответ будет асинхронным
  }

  if (msg.type === 'kosb-tabs') {
    listTabs(tabId).then(
      (tabs) => sendResponse({ ok: true, tabs }),
      () => sendResponse({ ok: false, tabs: [] })
    );
    return true;
  }

  if (msg.type === 'kosb-zoom') {
    handleZoom(tabId, msg.action).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true;
  }

  if (msg.type === 'kosb-open-page') {
    openPage(msg.page).then(
      () => sendResponse({ ok: true }),
      () => sendResponse({ ok: false })
    );
    return true;
  }
});

// ---------- Значок, вкладки, установка, команды ----------
chrome.tabs.onActivated.addListener(({ tabId }) => updateBadge(tabId));
chrome.tabs.onRemoved.addListener((tabId) => {
  tabNetwork.delete(tabId);
  tabCosmetic.delete(tabId);
});

if (chrome.action && chrome.action.onClicked) {
  chrome.action.onClicked.addListener(() => { openPage('settings'); });
}

if (chrome.commands && chrome.commands.onCommand) {
  chrome.commands.onCommand.addListener(async (command, tab) => {
    if (command === 'open-settings') {
      openPage('settings');
      return;
    }
    if (command === 'open-tab-search') {
      let target = tab;
      if (!target) {
        try {
          const tabs = await kosbCall(chrome.tabs, 'query', { active: true, currentWindow: true });
          target = tabs && tabs[0];
        } catch (_) {}
      }
      if (target && target.id != null) {
        try {
          await kosbCall(chrome.tabs, 'sendMessage', target.id, { type: 'kosb-open-tab-search' });
        } catch (_) {}
      }
    }
  });
}

// При запуске браузера заменяем пустую стартовую вкладку Chromium на
// стартовую страницу kOSb: прямой переход chrome-extension:// из командной
// строки Chromium блокирует (ERR_BLOCKED_BY_CLIENT).
async function kosbOpenStartOnLaunch() {
  try {
    const startUrl = chrome.runtime.getURL('start.html');
    const tabs = (await kosbCall(chrome.tabs, 'query', {})) || [];
    if (tabs.some((t) => t.url === startUrl)) return;
    const active = tabs.find((t) => t.active) || tabs[0];
    if (!active || active.id == null) return;
    const url = active.url || '';
    const blank = url === '' || url === 'about:blank' ||
      url.startsWith('chrome://newtab') || url.startsWith('chrome://new-tab-page');
    if (!blank) return;
    await kosbCall(chrome.tabs, 'update', active.id, { url: startUrl });
  } catch (_) {}
}

chrome.runtime.onInstalled.addListener(() => {
  try { chrome.action.setBadgeBackgroundColor({ color: '#d98b5f' }); } catch (_) {}
  refreshSettings();
  kosbEnsureDefaultBookmarks();
  setTimeout(kosbOpenStartOnLaunch, 300);
});

chrome.runtime.onStartup.addListener(() => {
  refreshSettings();
  kosbEnsureDefaultBookmarks();
  setTimeout(kosbOpenStartOnLaunch, 300);
});

// Применяем настройки при старте service worker (на случай, если он проснулся
// не по событию установки/запуска).
refreshSettings();
