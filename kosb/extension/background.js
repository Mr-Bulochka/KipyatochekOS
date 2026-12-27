/* ==========================================================================
   kOSb Shield — фоновый service worker расширения
   ==========================================================================
   Отвечает за:
   - подсчёт заблокированных сетевых запросов (событие onRuleMatchedDebug);
   - подсчёт скрытых рекламных блоков (его присылает content.js);
   - цифру на значке расширения (сколько заблокировано на текущей вкладке);
   - команды вкладок из content.js: следующая/предыдущая/новая/закрыть.

   Списки блокировки лежат в rules/ads.json и rules/trackers.json.
   ========================================================================== */

const tabNetwork = new Map();   // tabId -> сколько сетевых запросов заблокировано
const tabCosmetic = new Map();  // tabId -> сколько рекламных блоков скрыто
let totalBlocked = 0;           // всего заблокировано (хранится в storage.local)
let saveTimer = null;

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

// ---------- Команды вкладок ----------
async function handleTabCommand(action, tabId) {
  if (action === 'new') {
    await chrome.tabs.create({ active: true });
    return { ok: true };
  }
  if (action === 'close') {
    if (tabId != null && tabId >= 0) await chrome.tabs.remove(tabId);
    return { ok: true };
  }

  const tabs = await chrome.tabs.query({ currentWindow: true });
  tabs.sort((a, b) => a.index - b.index);
  const idx = tabs.findIndex((t) => t.id === tabId);
  if (idx < 0) return { ok: false };

  let target = null;
  if (action === 'next') target = tabs[(idx + 1) % tabs.length];
  else if (action === 'prev') target = tabs[(idx - 1 + tabs.length) % tabs.length];
  else if (action === 'first') target = tabs[0];
  else if (action === 'last') target = tabs[tabs.length - 1];
  if (!target) return { ok: false };

  await chrome.tabs.update(target.id, { active: true });
  return { ok: true };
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
    handleTabCommand(msg.action, tabId).then(
      (res) => sendResponse(res),
      () => sendResponse({ ok: false })
    );
    return true; // ответ будет асинхронным
  }
});

chrome.tabs.onActivated.addListener(({ tabId }) => updateBadge(tabId));
chrome.tabs.onRemoved.addListener((tabId) => {
  tabNetwork.delete(tabId);
  tabCosmetic.delete(tabId);
});
chrome.runtime.onInstalled.addListener(() => {
  try { chrome.action.setBadgeBackgroundColor({ color: '#d98b5f' }); } catch (_) {}
});
