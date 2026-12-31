/* ==========================================================================
   kOSb Shield — фоновый service worker расширения
   ==========================================================================
   Отвечает за:
   - подсчёт заблокированных сетевых запросов (событие onRuleMatchedDebug);
   - подсчёт скрытых рекламных блоков (его присылает content.js);
   - цифру на значке расширения (сколько заблокировано на текущей вкладке);
   - применение настроек: вкл/выкл статических списков, свои домены
     (динамические правила declarativeNetRequest), HTTPS-only, запрет Referer,
     сторонние cookie, фингерпринтинг, размер шрифта;
   - очистку данных при выходе (если включено в настройках);
   - команды вкладок: переключение, переход по номеру, поиск по вкладкам,
     закрепление, группы, недавно закрытые, сплит-вью, боковая панель;
   - масштаб страницы, открытие страниц расширения;
   - омнибокс (история/закладки/поиск);
   - стандартные закладки при первом запуске.

   Списки блокировки лежат в rules/ads.json, rules/trackers.json,
   rules/https.json и rules/referrer.json.
   ========================================================================== */

importScripts('shared.js');

const tabNetwork = new Map();   // tabId -> сколько сетевых запросов заблокировано
const tabCosmetic = new Map();  // tabId -> сколько рекламных блоков скрыто
const tabBreakdown = new Map(); // tabId -> { blocked, custom, https, referrer }
let totalBlocked = 0;           // всего заблокировано (хранится в storage.local)
let saveTimer = null;
let refreshTimer = null;
let currentSettings = { ...KOSB_DEFAULTS };
const statsNotifyTimers = new Map();

const CUSTOM_RULE_BASE = 10000;
const SHIELD_ALLOW_BASE = 20000;
const MAX_SHIELD_ALLOW_RULES = 500;
const FP_EXCLUDE_MAX = 200;
const FINGERPRINT_SCRIPT_ID = 'kosb-fingerprint';
const BLOCK_RESOURCE_TYPES = [
  'sub_frame', 'stylesheet', 'script', 'image', 'font', 'object',
  'xmlhttprequest', 'ping', 'csp_report', 'media', 'websocket', 'other'
];
const ALL_RESOURCE_TYPES = ['main_frame', ...BLOCK_RESOURCE_TYPES];
const GROUP_COLORS = ['grey', 'blue', 'red', 'yellow', 'green', 'pink', 'purple', 'cyan', 'orange'];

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

function buildStats(tabId) {
  tabId = Number(tabId);
  const b = tabBreakdown.get(tabId) || { blocked: 0, custom: 0, https: 0, referrer: 0 };
  const network = tabId >= 0 ? (tabNetwork.get(tabId) || 0) : 0;
  const cosmetic = tabId >= 0 ? (tabCosmetic.get(tabId) || 0) : 0;
  return {
    page: network + cosmetic,
    network,
    cosmetic,
    total: totalBlocked,
    blocked: b.blocked || 0,
    custom: b.custom || 0,
    https: b.https || 0,
    referrer: b.referrer || 0,
    fingerprint: !!currentSettings.fingerprintProtection,
    httpsOnly: !!currentSettings.httpsOnly,
    blockThirdPartyCookies: !!currentSettings.blockThirdPartyCookies,
    blockReferrer: !!currentSettings.blockReferrer,
    clearOnExit: !!currentSettings.clearOnExit
  };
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

// Сообщаем content.js обновлённую статистику (для счётчика приватности на странице).
function notifyTabStats(tabId) {
  if (tabId == null || tabId < 0) return;
  if (statsNotifyTimers.has(tabId)) return;
  const timer = setTimeout(() => {
    statsNotifyTimers.delete(tabId);
    try {
      chrome.tabs.sendMessage(tabId, { type: 'kosb-stats-update', stats: buildStats(tabId) }, () => {
        void chrome.runtime.lastError;
      });
    } catch (_) {}
  }, 150);
  statsNotifyTimers.set(tabId, timer);
}

// onRuleMatchedDebug доступен только для распакованного расширения
// (kOSb загружает расширение через --load-extension, так что работает).
if (chrome.declarativeNetRequest && chrome.declarativeNetRequest.onRuleMatchedDebug) {
  chrome.declarativeNetRequest.onRuleMatchedDebug.addListener((info) => {
    const tabId = info && info.request ? Number(info.request.tabId) : -1;
    if (!Number.isFinite(tabId) || tabId < 0) return;
    const rulesetId = info.rule ? info.rule.rulesetId : '';
    const ruleId = info.rule ? Number(info.rule.ruleId) || 0 : 0;
    // Разрешающие правила для сайтов с выключенным щитом не считаем блокировкой.
    if (rulesetId === '_dynamic' && ruleId >= SHIELD_ALLOW_BASE) return;
    const b = tabBreakdown.get(tabId) || { blocked: 0, custom: 0, https: 0, referrer: 0 };

    if (rulesetId === 'https') {
      b.https++;
      tabBreakdown.set(tabId, b);
      notifyTabStats(tabId);
      return;
    }
    if (rulesetId === 'referrer') {
      b.referrer++;
      tabBreakdown.set(tabId, b);
      notifyTabStats(tabId);
      return;
    }

    if (rulesetId === '_dynamic') b.custom++;
    else b.blocked++;
    tabBreakdown.set(tabId, b);
    tabNetwork.set(tabId, (tabNetwork.get(tabId) || 0) + 1);
    totalBlocked++;
    saveTotalSoon();
    updateBadge(tabId);
    notifyTabStats(tabId);
  });
}

// ---------- Применение настроек ----------
async function applyPrivacyApi(settings) {
  if (!chrome.privacy) return;
  const set = async (target, name, value) => {
    try {
      if (target && target[name]) await kosbCall(target[name], 'set', { value });
    } catch (_) {}
  };
  const websites = chrome.privacy.websites;
  const network = chrome.privacy.network;
  const services = chrome.privacy.services;

  // Сторонние cookie, Referer и <a ping>.
  await set(websites, 'thirdPartyCookiesAllowed', !settings.blockThirdPartyCookies);
  await set(websites, 'referrersEnabled', !settings.blockReferrer);
  await set(websites, 'hyperlinkAuditingEnabled', !settings.blockReferrer);
  await set(websites, 'doNotTrackEnabled', true);

  // Privacy Sandbox: рекламные API и темы выключены всегда.
  await set(websites, 'topicsEnabled', false);
  await set(websites, 'fledgeEnabled', false);
  await set(websites, 'adMeasurementEnabled', false);

  // Предзагрузка DNS/соединений, WebRTC и телеметрия браузера.
  await set(network, 'networkPredictionEnabled', false);
  await set(network, 'webRTCIPHandlingPolicy', settings.fingerprintProtection ? 'disable_non_proxied_udp' : 'default');
  await set(network, 'webRTCNonProxiedUdpEnabled', false);
  await set(network, 'webRTCMultipleRoutesEnabled', false);
  await set(services, 'searchSuggestEnabled', false);
  await set(services, 'safeBrowsingExtendedReportingEnabled', false);
  await set(services, 'translationServiceEnabled', false);
  await set(services, 'spellingServiceEnabled', false);
  await set(services, 'alternateErrorPagesEnabled', false);
  await set(services, 'hotwordSearchEnabled', false);
}

// Опасные разрешения по умолчанию запрещены (геолокация, камера, микрофон,
// уведомления, датчики, автозапуск, платежи, буфер обмена). При выключенной
// настройке возвращаем стандартное поведение Chromium («спрашивать»/разрешить
// автозапуск). Неподдерживаемые в сборке типы просто пропускаем.
async function applyContentSettings(settings) {
  if (!chrome.contentSettings) return;
  const block = settings.blockDangerousPermissions !== false;
  const types = [
    'location', 'geolocation', 'camera', 'microphone', 'notifications',
    'autoplay', 'payment', 'clipboard', 'sensors', 'motion'
  ];
  for (const type of types) {
    const api = chrome.contentSettings[type];
    if (!api || typeof api.set !== 'function') continue;
    const setting = block ? 'block' : (type === 'autoplay' ? 'allow' : 'ask');
    try {
      await kosbCall(api, 'set', {
        primaryPattern: '<all_urls>',
        secondaryPattern: '<all_urls>',
        setting
      });
    } catch (_) {
      try {
        await kosbCall(api, 'set', { primaryPattern: '<all_urls>', setting });
      } catch (_) {}
    }
  }
}

function hostToMatchPattern(host) {
  const h = String(host || '').trim().toLowerCase();
  if (!h || h.length > 253) return '';
  if (!/^[a-z0-9.-]+$/.test(h) && !/^\[[0-9a-f:]+\]$/.test(h)) return '';
  const isIp = /^\d{1,3}(?:\.\d{1,3}){3}$/.test(h) || h.includes(':');
  if (isIp || !h.includes('.')) return '*://' + h + '/*';
  return '*://*.' + h + '/*';
}

async function getSiteOverrides() {
  const result = { shieldDisabled: [], fpDisabled: [] };
  try {
    const all = await kosbCall(chrome.storage.local, 'get', null);
    for (const [key, value] of Object.entries(all || {})) {
      if (value !== false) continue;
      if (key.startsWith('kosb:shield:')) {
        const host = key.slice('kosb:shield:'.length);
        if (host) result.shieldDisabled.push(host);
      } else if (key.startsWith('kosb:fp:')) {
        const host = key.slice('kosb:fp:'.length);
        if (host) result.fpDisabled.push(host);
      }
    }
  } catch (_) {}
  result.shieldDisabled = [...new Set(result.shieldDisabled)].slice(0, MAX_SHIELD_ALLOW_RULES);
  result.fpDisabled = [...new Set(result.fpDisabled)].slice(0, FP_EXCLUDE_MAX);
  return result;
}

async function ensureFingerprintScript(enabled, excludedHosts) {
  if (!chrome.scripting) return;
  try {
    const excludeMatches = (excludedHosts || []).map(hostToMatchPattern).filter(Boolean);
    const desired = {
      js: ['fingerprint.js'],
      matches: ['<all_urls>'],
      excludeMatches,
      runAt: 'document_start',
      allFrames: true,
      world: 'MAIN',
      persistAcrossSessions: true
    };
    const registered = await kosbCall(chrome.scripting, 'getRegisteredContentScripts', { ids: [FINGERPRINT_SCRIPT_ID] });
    const existing = (registered || []).find((s) => s.id === FINGERPRINT_SCRIPT_ID);
    if (enabled) {
      if (!existing) {
        await kosbCall(chrome.scripting, 'registerContentScripts', [{ id: FINGERPRINT_SCRIPT_ID, ...desired }]);
      } else {
        const current = (existing.excludeMatches || []).slice().sort();
        const next = excludeMatches.slice().sort();
        if (JSON.stringify(current) !== JSON.stringify(next) || existing.world !== 'MAIN') {
          try {
            await kosbCall(chrome.scripting, 'updateContentScripts', [{ id: FINGERPRINT_SCRIPT_ID, ...desired }]);
          } catch (_) {
            await kosbCall(chrome.scripting, 'unregisterContentScripts', { ids: [FINGERPRINT_SCRIPT_ID] });
            await kosbCall(chrome.scripting, 'registerContentScripts', [{ id: FINGERPRINT_SCRIPT_ID, ...desired }]);
          }
        }
      }
    } else if (existing) {
      await kosbCall(chrome.scripting, 'unregisterContentScripts', { ids: [FINGERPRINT_SCRIPT_ID] });
    }
  } catch (_) {}
}

async function clearBrowsingData() {
  if (!chrome.browsingData) return { ok: false, error: 'browsingData недоступен' };
  try {
    await kosbCall(chrome.browsingData, 'remove', { since: 0, originTypes: { unprotectedWeb: true } }, {
      cache: true,
      cacheStorage: true,
      cookies: true,
      history: true,
      indexedDB: true,
      localStorage: true,
      serviceWorkers: true,
      formData: true,
      fileSystems: true,
      downloads: true
    });
    tabNetwork.clear();
    tabCosmetic.clear();
    tabBreakdown.clear();
    try {
      const tabs = await kosbCall(chrome.tabs, 'query', {});
      for (const tab of tabs || []) {
        updateBadge(tab.id);
        notifyTabStats(tab.id);
      }
    } catch (_) {}
    return { ok: true };
  } catch (e) {
    return { ok: false, error: String(e && e.message || e) };
  }
}

async function applySettings(settings) {
  currentSettings = settings;

  // 1. Статические списки: реклама/трекеры, HTTPS-only, запрет Referer.
  try {
    const enableRulesetIds = [];
    const disableRulesetIds = [];
    if (settings.adblock) enableRulesetIds.push('ads', 'trackers');
    else disableRulesetIds.push('ads', 'trackers');
    if (settings.httpsOnly) enableRulesetIds.push('https');
    else disableRulesetIds.push('https');
    if (settings.blockReferrer) enableRulesetIds.push('referrer');
    else disableRulesetIds.push('referrer');
    const update = {};
    if (enableRulesetIds.length) update.enableRulesetIds = enableRulesetIds;
    if (disableRulesetIds.length) update.disableRulesetIds = disableRulesetIds;
    if (Object.keys(update).length) {
      await kosbCall(chrome.declarativeNetRequest, 'updateEnabledRulesets', update);
    }
  } catch (_) {}

  // 2. Свои домены и исключения щита для сайтов — динамические правила.
  const overrides = await getSiteOverrides();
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
      overrides.shieldDisabled.forEach((host, i) => {
        addRules.push({
          id: SHIELD_ALLOW_BASE + i,
          priority: 100,
          action: { type: 'allow' },
          condition: {
            urlFilter: '*',
            initiatorDomains: [host],
            resourceTypes: BLOCK_RESOURCE_TYPES
          }
        });
      });
    }
    await kosbCall(chrome.declarativeNetRequest, 'updateDynamicRules', { removeRuleIds, addRules });
  } catch (_) {}

  // 3. Приватность через chrome.privacy и contentSettings (cookie, Referer,
  //    WebRTC, Privacy Sandbox, опасные разрешения).
  await applyPrivacyApi(settings);
  await applyContentSettings(settings);

  // 4. Защита от фингерпринтинга — MAIN-world content script (с исключениями сайтов).
  await ensureFingerprintScript(settings.fingerprintProtection, overrides.fpDisabled);

  // 5. Размер шрифта по умолчанию для страниц.
  try {
    if (chrome.fontSettings && chrome.fontSettings.setDefaultFontSize) {
      await kosbCall(chrome.fontSettings, 'setDefaultFontSize', { pixelSize: settings.fontSize });
    }
  } catch (_) {}

  // 6. Если блокировка выключена — обнуляем счётчики на значках.
  if (!settings.adblock) {
    tabNetwork.clear();
    tabCosmetic.clear();
    tabBreakdown.clear();
    try {
      const tabs = await kosbCall(chrome.tabs, 'query', {});
      for (const tab of tabs || []) updateBadge(tab.id);
    } catch (_) {}
  }

  // 7. Обновляем счётчик приватности на открытых вкладках.
  try {
    const tabs = await kosbCall(chrome.tabs, 'query', {});
    for (const tab of tabs || []) notifyTabStats(tab.id);
  } catch (_) {}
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
    const keys = Object.keys(changes || {});
    if (changes[KOSB_SETTINGS_KEY]) {
      scheduleRefresh();
      return;
    }
    if (area === 'local' && keys.some((k) => k.startsWith('kosb:shield:') || k.startsWith('kosb:fp:'))) {
      scheduleRefresh();
    }
  });
}

// ---------- Страницы расширения ----------
async function openPage(page) {
  const pages = {
    settings: 'settings.html',
    history: 'history.html',
    bookmarks: 'bookmarks.html',
    start: 'start.html',
    tabs: 'tabs.html',
    split: 'split.html',
    sidepanel: 'sidepanel.html'
  };
  const file = pages[page] || pages.settings;
  await kosbCall(chrome.tabs, 'create', { url: chrome.runtime.getURL(file), active: true });
}

// ---------- Боковая панель вертикальных вкладок ----------
async function openSidePanel(tabId) {
  try {
    let windowId = null;
    if (tabId != null && tabId >= 0) {
      const tab = await kosbCall(chrome.tabs, 'get', tabId);
      windowId = tab && tab.windowId;
    }
    if (windowId == null) {
      const win = await kosbCall(chrome.windows, 'getLastFocused', {});
      windowId = win && win.id;
    }
    if (chrome.sidePanel && chrome.sidePanel.open && windowId != null) {
      const maybe = chrome.sidePanel.open({ windowId });
      if (maybe && typeof maybe.then === 'function') await maybe;
      return { ok: true, mode: 'sidepanel' };
    }
  } catch (_) {}
  // Запасной вариант: открыть вертикальные вкладки отдельной страницей.
  try {
    await kosbCall(chrome.tabs, 'create', { url: chrome.runtime.getURL('tabs.html'), active: true });
    return { ok: true, mode: 'tab' };
  } catch (_) {
    return { ok: false };
  }
}

// ---------- Сплит-вью ----------
async function openSplitView(tabId, payload) {
  const p = payload || {};
  const mode = p.mode === 'iframe' ? 'iframe' : 'windows';
  let currentTab = null;
  try {
    if (tabId != null && tabId >= 0) currentTab = await kosbCall(chrome.tabs, 'get', tabId);
  } catch (_) {}
  const currentUrl = (currentTab && currentTab.url) || chrome.runtime.getURL('start.html');

  if (mode === 'iframe') {
    const left = p.leftUrl || currentUrl;
    const right = p.rightUrl || chrome.runtime.getURL('start.html');
    const url = chrome.runtime.getURL('split.html') +
      '?left=' + encodeURIComponent(left) + '&right=' + encodeURIComponent(right);
    try {
      await kosbCall(chrome.tabs, 'create', { url, active: true });
      return { ok: true, mode: 'iframe' };
    } catch (_) {
      return { ok: false };
    }
  }

  // Два окна рядом: текущее окно — левая половина, новое — правая.
  try {
    let win = null;
    if (currentTab && currentTab.windowId != null) {
      win = await kosbCall(chrome.windows, 'get', currentTab.windowId);
    }
    if (!win) win = await kosbCall(chrome.windows, 'getLastFocused', {});
    const bounds = {
      left: win && typeof win.left === 'number' ? win.left : 0,
      top: win && typeof win.top === 'number' ? win.top : 0,
      width: (win && win.width) || 1200,
      height: (win && win.height) || 800
    };
    const half = Math.max(320, Math.floor(bounds.width / 2));
    const rightWidth = Math.max(320, bounds.width - half);
    const newUrl = p.url || chrome.runtime.getURL('start.html');
    if (win && win.id != null) {
      try {
        await kosbCall(chrome.windows, 'update', win.id, {
          left: bounds.left,
          top: bounds.top,
          width: half,
          height: bounds.height,
          state: 'normal'
        });
      } catch (_) {}
    }
    try {
      await kosbCall(chrome.windows, 'create', {
        url: newUrl,
        left: bounds.left + half,
        top: bounds.top,
        width: rightWidth,
        height: bounds.height,
        type: 'normal',
        focused: true
      });
    } catch (_) {
      // В некоторых окружениях (headless, маленький экран) точные границы
      // запрещены — открываем второе окно без позиционирования.
      await kosbCall(chrome.windows, 'create', { url: newUrl, type: 'normal', focused: true });
    }
    return { ok: true, mode: 'windows' };
  } catch (e) {
    return { ok: false, error: String(e && e.message || e) };
  }
}

// ---------- Недавно закрытые вкладки ----------
// В chrome.sessions идентификатор сессии лежит в tab.sessionId / window.sessionId.
function sessionIdOf(entry) {
  if (entry && entry.tab && entry.tab.sessionId) return entry.tab.sessionId;
  if (entry && entry.window && entry.window.sessionId) return entry.window.sessionId;
  return (entry && entry.sessionId) || '';
}

async function recentlyClosedList() {
  if (!chrome.sessions) return [];
  try {
    const entries = await kosbCall(chrome.sessions, 'getRecentlyClosed', { maxResults: 25 });
    return (entries || []).map((entry) => {
      if (entry.tab) {
        return {
          sessionId: sessionIdOf(entry),
          type: 'tab',
          title: entry.tab.title || entry.tab.url || 'Вкладка',
          url: entry.tab.url || '',
          time: entry.lastModified || 0
        };
      }
      if (entry.window) {
        const tabs = entry.window.tabs || [];
        return {
          sessionId: sessionIdOf(entry),
          type: 'window',
          title: 'Окно (' + tabs.length + ' вкл.)',
          url: tabs[0] ? (tabs[0].url || '') : '',
          tabs: tabs.map((t) => ({ title: t.title || '', url: t.url || '' })),
          time: entry.lastModified || 0
        };
      }
      return null;
    }).filter(Boolean);
  } catch (_) {
    return [];
  }
}

async function reopenRecentlyClosed(sessionId) {
  if (!chrome.sessions) return { ok: false };
  try {
    if (sessionId) {
      await kosbCall(chrome.sessions, 'restore', sessionId);
      return { ok: true };
    }
    const entries = await kosbCall(chrome.sessions, 'getRecentlyClosed', { maxResults: 10 });
    const first = (entries || []).find((e) => e.tab || e.window);
    if (!first) return { ok: false, empty: true };
    const sid = sessionIdOf(first);
    if (sid) await kosbCall(chrome.sessions, 'restore', sid);
    else await kosbCall(chrome.sessions, 'restore');
    return { ok: true };
  } catch (e) {
    return { ok: false, error: String(e && e.message || e) };
  }
}

// ---------- Группы вкладок ----------
async function groupTabIds(tabId, payload) {
  const p = payload || {};
  const ids = Array.isArray(p.tabIds) ? p.tabIds.map(Number).filter(Boolean) : [];
  if (ids.length) return ids;
  if (tabId != null && tabId >= 0) return [tabId];
  return [];
}

async function handleGroupCommand(action, tabId, payload) {
  const p = payload || {};
  try {
    if (action === 'create') {
      const tabIds = await groupTabIds(tabId, p);
      if (!tabIds.length) return { ok: false };
      const tab = await kosbCall(chrome.tabs, 'get', tabIds[0]);
      const groupId = await kosbCall(chrome.tabs, 'group', {
        tabIds,
        createProperties: { windowId: tab.windowId }
      });
      const title = String(p.title || '').trim().slice(0, 40);
      const color = GROUP_COLORS.includes(p.color) ? p.color : 'blue';
      await kosbCall(chrome.tabGroups, 'update', groupId, {
        title,
        color,
        collapsed: p.collapsed === true
      });
      return { ok: true, groupId };
    }
    if (action === 'update') {
      const groupId = Number(p.groupId);
      if (!groupId) return { ok: false };
      const patch = {};
      if (typeof p.title === 'string') patch.title = p.title.trim().slice(0, 40);
      if (GROUP_COLORS.includes(p.color)) patch.color = p.color;
      if (typeof p.collapsed === 'boolean') patch.collapsed = p.collapsed;
      await kosbCall(chrome.tabGroups, 'update', groupId, patch);
      return { ok: true, groupId };
    }
    if (action === 'add') {
      const groupId = Number(p.groupId);
      const tabIds = await groupTabIds(tabId, p);
      if (!groupId || !tabIds.length) return { ok: false };
      await kosbCall(chrome.tabs, 'group', { groupId, tabIds });
      return { ok: true, groupId };
    }
    if (action === 'ungroup') {
      let tabIds = await groupTabIds(tabId, p);
      if (p.groupId) {
        const tabs = await kosbCall(chrome.tabs, 'query', { groupId: Number(p.groupId) });
        tabIds = (tabs || []).map((t) => t.id);
      }
      if (!tabIds.length) return { ok: false };
      await kosbCall(chrome.tabs, 'ungroup', tabIds);
      return { ok: true };
    }
    return { ok: false };
  } catch (e) {
    return { ok: false, error: String(e && e.message || e) };
  }
}

// ---------- Команды вкладок ----------
// Если команда пришла со страницы расширения (sender.tab нет), берём tabId
// из сообщения или активную вкладку последнего окна.
async function resolveTabId(tabId, payload) {
  const p = payload || {};
  if (p.tabId != null && Number(p.tabId) >= 0) return Number(p.tabId);
  if (tabId != null && tabId >= 0) return tabId;
  try {
    const tabs = await kosbCall(chrome.tabs, 'query', { active: true, lastFocusedWindow: true });
    if (tabs && tabs[0]) return tabs[0].id;
  } catch (_) {}
  return -1;
}

async function handleTabCommand(action, tabId, payload) {
  const p = payload || {};
  const targetTabId = await resolveTabId(tabId, p);
  if (action === 'new') {
    const create = { active: true };
    if (p.url) create.url = p.url;
    await kosbCall(chrome.tabs, 'create', create);
    return { ok: true };
  }
  if (action === 'close') {
    if (targetTabId >= 0) await kosbCall(chrome.tabs, 'remove', targetTabId);
    return { ok: true };
  }
  if (action === 'activate') {
    const targetId = Number(p.tabId);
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
  if (action === 'pin' || action === 'unpin' || action === 'toggle-pin') {
    if (targetTabId < 0) return { ok: false };
    try {
      const tab = await kosbCall(chrome.tabs, 'get', targetTabId);
      if (!tab) return { ok: false };
      const pinned = action === 'pin' ? true : action === 'unpin' ? false : !tab.pinned;
      await kosbCall(chrome.tabs, 'update', targetTabId, { pinned });
      return { ok: true, pinned };
    } catch (_) {
      return { ok: false };
    }
  }
  if (action === 'reopen') {
    return reopenRecentlyClosed(p.sessionId);
  }
  if (action === 'split') {
    return openSplitView(targetTabId, p);
  }
  if (action === 'sidepanel') {
    return openSidePanel(targetTabId);
  }
  if (action === 'group') {
    return handleGroupCommand(p.groupAction || 'create', targetTabId, p);
  }

  const tabs = await kosbCall(chrome.tabs, 'query', { currentWindow: true });
  const sorted = (tabs || []).slice().sort((a, b) => a.index - b.index);

  if (action === 'number') {
    const n = Number(p.number);
    if (!Number.isInteger(n) || n < 1 || n > 9) return { ok: false };
    const target = n === 9 ? sorted[sorted.length - 1] : sorted[n - 1];
    if (!target) return { ok: false };
    await kosbCall(chrome.tabs, 'update', target.id, { active: true });
    return { ok: true };
  }

  const idx = sorted.findIndex((t) => t.id === targetTabId);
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

// Список вкладок для поиска и вертикальной панели (сначала текущее окно).
async function listTabs(senderTabId) {
  const all = await kosbCall(chrome.tabs, 'query', {});
  const senderTab = (all || []).find((t) => t.id === senderTabId);
  const currentWindowId = senderTab ? senderTab.windowId : null;
  let groups = [];
  try {
    groups = (await kosbCall(chrome.tabGroups, 'query', {})) || [];
  } catch (_) {}
  const groupMap = new Map(groups.map((g) => [g.id, g]));
  const tabs = (all || [])
    .slice()
    .sort((a, b) => {
      const aw = a.windowId === currentWindowId ? 0 : 1;
      const bw = b.windowId === currentWindowId ? 0 : 1;
      if (aw !== bw) return aw - bw;
      if (a.windowId !== b.windowId) return a.windowId - b.windowId;
      return a.index - b.index;
    })
    .map((t) => {
      const g = t.groupId != null && t.groupId >= 0 ? groupMap.get(t.groupId) : null;
      return {
        id: t.id,
        index: t.index,
        windowId: t.windowId,
        title: t.title || '',
        url: t.url || '',
        active: !!t.active,
        currentWindow: t.windowId === currentWindowId,
        pinned: !!t.pinned,
        groupId: t.groupId != null ? t.groupId : -1,
        group: g ? { id: g.id, title: g.title || '', color: g.color || 'grey', collapsed: !!g.collapsed } : null,
        favIconUrl: t.favIconUrl || ''
      };
    });
  return {
    tabs,
    groups: groups.map((g) => ({ id: g.id, title: g.title || '', color: g.color || 'grey', collapsed: !!g.collapsed, windowId: g.windowId }))
  };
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

// ---------- Сообщения от content.js и страниц расширения ----------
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
      notifyTabStats(tabId);
    }
    sendResponse({ ok: true });
    return;
  }

  if (msg.type === 'kosb-stats') {
    let statsTabId = tabId;
    if (msg.tabId != null && Number.isFinite(Number(msg.tabId))) {
      statsTabId = Number(msg.tabId);
    }
    sendResponse(buildStats(statsTabId));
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
      (res) => sendResponse({ ok: true, ...res }),
      () => sendResponse({ ok: false, tabs: [], groups: [] })
    );
    return true;
  }

  if (msg.type === 'kosb-group') {
    handleGroupCommand(msg.action || 'create', tabId, msg).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true;
  }

  if (msg.type === 'kosb-recently-closed') {
    recentlyClosedList().then(
      (items) => sendResponse({ ok: true, items }),
      () => sendResponse({ ok: false, items: [] })
    );
    return true;
  }

  if (msg.type === 'kosb-reopen-closed') {
    reopenRecentlyClosed(msg.sessionId).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true;
  }

  if (msg.type === 'kosb-split') {
    openSplitView(tabId, msg).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true;
  }

  if (msg.type === 'kosb-open-sidepanel') {
    openSidePanel(tabId).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true;
  }

  if (msg.type === 'kosb-clear-data') {
    clearBrowsingData().then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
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
chrome.tabs.onActivated.addListener(({ tabId }) => {
  updateBadge(tabId);
  notifyTabStats(tabId);
});
chrome.tabs.onRemoved.addListener((tabId) => {
  tabNetwork.delete(tabId);
  tabCosmetic.delete(tabId);
  tabBreakdown.delete(tabId);
  const timer = statsNotifyTimers.get(tabId);
  if (timer) {
    clearTimeout(timer);
    statsNotifyTimers.delete(tabId);
  }
});

// Очистка данных при закрытии последнего окна (если включено в настройках).
if (chrome.windows && chrome.windows.onRemoved) {
  chrome.windows.onRemoved.addListener(async () => {
    try {
      if (!currentSettings.clearOnExit) return;
      const wins = await kosbCall(chrome.windows, 'getAll', {});
      if ((wins || []).length === 0) await clearBrowsingData();
    } catch (_) {}
  });
}

if (chrome.action && chrome.action.onClicked) {
  chrome.action.onClicked.addListener((tab) => {
    if (currentSettings.verticalTabs) {
      openSidePanel(tab && tab.id);
    } else {
      openPage('settings');
    }
  });
}

if (chrome.commands && chrome.commands.onCommand) {
  chrome.commands.onCommand.addListener(async (command, tab) => {
    if (command === 'open-settings') {
      openPage('settings');
      return;
    }
    if (command === 'open-vertical-tabs') {
      openSidePanel(tab && tab.id);
      return;
    }
    if (command === 'reopen-closed-tab') {
      reopenRecentlyClosed();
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

// ---------- Омнибокс (адресная строка: kosb <запрос>) ----------
function escapeOmnibox(text) {
  return String(text || '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

if (chrome.omnibox) {
  try {
    chrome.omnibox.setDefaultSuggestion({ description: 'kOSb: история, закладки или поиск' });
  } catch (_) {}

  chrome.omnibox.onInputChanged.addListener(async (text, suggest) => {
    const q = String(text || '').trim();
    if (!q) { suggest([]); return; }
    const results = [];
    try {
      if (chrome.history) {
        const hist = await kosbCall(chrome.history, 'search', { text: q, maxResults: 5, startTime: 0 });
        for (const h of hist || []) {
          if (h && h.url) results.push({ content: h.url, description: escapeOmnibox(h.title || h.url) + ' — ' + escapeOmnibox(h.url) });
        }
      }
    } catch (_) {}
    try {
      if (chrome.bookmarks) {
        const bms = await kosbCall(chrome.bookmarks, 'search', q);
        for (const b of (bms || []).slice(0, 5)) {
          if (b && b.url) results.push({ content: b.url, description: escapeOmnibox(b.title || b.url) + ' — ' + escapeOmnibox(b.url) });
        }
      }
    } catch (_) {}
    const seen = new Set();
    const unique = [];
    for (const r of results) {
      if (seen.has(r.content)) continue;
      seen.add(r.content);
      unique.push(r);
    }
    const settings = await kosbSettingsGet();
    const engine = KOSB_ENGINES[settings.engine] || KOSB_ENGINES.ddg;
    unique.push({
      content: engine.url + encodeURIComponent(q),
      description: 'Искать: ' + escapeOmnibox(q) + ' (' + escapeOmnibox(engine.name) + ')'
    });
    suggest(unique.slice(0, 8));
  });

  chrome.omnibox.onInputEntered.addListener(async (text, disposition) => {
    const value = String(text || '').trim();
    if (!value) return;
    let url = null;
    if (/^(https?:\/\/|file:\/\/|about:)/i.test(value)) url = value;
    else if (kosbLooksLikeUrl(value)) url = kosbNormalizeUrl(value);
    if (!url) {
      const settings = await kosbSettingsGet();
      const engine = KOSB_ENGINES[settings.engine] || KOSB_ENGINES.ddg;
      url = engine.url + encodeURIComponent(value);
    }
    try {
      if (disposition === 'newForegroundTab') {
        await kosbCall(chrome.tabs, 'create', { url, active: true });
      } else if (disposition === 'newBackgroundTab') {
        await kosbCall(chrome.tabs, 'create', { url, active: false });
      } else {
        const tabs = await kosbCall(chrome.tabs, 'query', { active: true, currentWindow: true });
        if (tabs && tabs[0]) await kosbCall(chrome.tabs, 'update', tabs[0].id, { url });
        else await kosbCall(chrome.tabs, 'create', { url, active: true });
      }
    } catch (_) {}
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
