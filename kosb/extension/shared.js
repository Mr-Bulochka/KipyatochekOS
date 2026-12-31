/* ==========================================================================
   kOSb — общие настройки и помощники
   ==========================================================================
   Подключается в background.js (importScripts), content.js (через manifest),
   на страницах расширения (settings/history/bookmarks/start) и на стартовой
   странице, открытой как file:// (тогда вместо chrome.storage используется
   localStorage).
   ========================================================================== */

// Постоянный ID расширения. Он получается из поля "key" в manifest.json,
// поэтому ссылки chrome-extension://<id>/... работают и со стартовой страницы.
const KOSB_EXT_ID = 'elleenocadebamblnnbjpkknaabhpfee';
const KOSB_SETTINGS_KEY = 'kosb:settings';

const KOSB_DEFAULTS = {
  engine: 'ddg',
  adblock: true,
  darkSites: false,
  readerEnabled: true,
  fontSize: 16,
  customBlockDomains: [],
  // Приватность
  httpsOnly: true,
  blockThirdPartyCookies: true,
  fingerprintProtection: true,
  blockDangerousPermissions: true,
  blockReferrer: true,
  clearOnExit: false,
  showPrivacyCounter: true,
  dohMode: 'secure',
  dohProvider: 'cloudflare',
  dohTemplate: '',
  // Вкладки
  verticalTabs: false,
  splitView: false,
  omniboxSuggestions: true
};

const KOSB_ENGINES = {
  ddg: { name: 'DuckDuckGo', url: 'https://duckduckgo.com/?q=' },
  google: { name: 'Google', url: 'https://www.google.com/search?q=' },
  yandex: { name: 'Яндекс', url: 'https://yandex.ru/search/?text=' },
  brave: { name: 'Brave', url: 'https://search.brave.com/search?q=' },
  wiki: { name: 'Википедия', url: 'https://ru.wikipedia.org/w/index.php?search=' }
};

// DoH-провайдеры: шаблон DNS-over-HTTPS и bootstrap-пин для имени сервера.
// Те же значения продублированы в kOSb.ps1 и rootfs-gfx/usr/bin/kos-browser.
const KOSB_DOH_PROVIDERS = {
  cloudflare: {
    name: 'Cloudflare',
    template: 'https://cloudflare-dns.com/dns-query',
    bootstrap: 'MAP cloudflare-dns.com 1.1.1.1, MAP cloudflare-dns.com 1.0.0.1'
  },
  quad9: {
    name: 'Quad9',
    template: 'https://dns.quad9.net/dns-query',
    bootstrap: 'MAP dns.quad9.net 9.9.9.9, MAP dns.quad9.net 149.112.112.112'
  },
  google: {
    name: 'Google',
    template: 'https://dns.google/dns-query',
    bootstrap: 'MAP dns.google 8.8.8.8, MAP dns.google 8.8.4.4'
  },
  adguard: {
    name: 'AdGuard',
    template: 'https://dns.adguard-dns.com/dns-query',
    bootstrap: 'MAP dns.adguard-dns.com 94.140.14.14, MAP dns.adguard-dns.com 94.140.15.15'
  },
  custom: {
    name: 'Свой шаблон',
    template: '',
    bootstrap: ''
  }
};

const KOSB_DOH_MODES = ['secure', 'automatic', 'off'];

// Собираем флаги DoH для показа в настройках и для проверки.
function kosbDohFlags(settings) {
  const src = settings || {};
  const mode = KOSB_DOH_MODES.includes(src.dohMode) ? src.dohMode : KOSB_DEFAULTS.dohMode;
  if (mode === 'off') return [];
  const provider = KOSB_DOH_PROVIDERS[src.dohProvider] || KOSB_DOH_PROVIDERS[KOSB_DEFAULTS.dohProvider];
  const template = src.dohProvider === 'custom'
    ? String(src.dohTemplate || '').trim()
    : provider.template;
  if (!template) return [];
  const flags = [
    '--dns-over-https-mode=' + mode,
    '--dns-over-https-templates=' + template
  ];
  if (provider.bootstrap) flags.push('--host-resolver-rules="' + provider.bootstrap + '"');
  return flags;
}

const KOSB_DEFAULT_TILES = [
  { name: 'GitHub', url: 'https://github.com' },
  { name: 'Arch Wiki', url: 'https://wiki.archlinux.org' },
  { name: 'Omarchy', url: 'https://omarchy.org' },
  { name: 'DuckDuckGo', url: 'https://duckduckgo.com' },
  { name: 'Хабр', url: 'https://habr.com' },
  { name: 'YouTube', url: 'https://www.youtube.com' }
];

// Обёртка над callback-API Chrome, чтобы можно было пользоваться async/await.
function kosbCall(target, method, ...args) {
  return new Promise((resolve, reject) => {
    try {
      const fn = target && target[method];
      if (typeof fn !== 'function') {
        reject(new Error('Нет метода: ' + method));
        return;
      }
      let settled = false;
      const done = (res) => { if (!settled) { settled = true; resolve(res); } };
      const fail = (err) => { if (!settled) { settled = true; reject(err); } };
      const maybe = fn.call(target, ...args, (res) => {
        const err = typeof chrome !== 'undefined' && chrome.runtime && chrome.runtime.lastError;
        if (err) fail(new Error(err.message || String(err)));
        else done(res);
      });
      if (maybe && typeof maybe.then === 'function') maybe.then(done, fail);
    } catch (e) {
      reject(e);
    }
  });
}

async function kosbAreaGet(area, keys) {
  try {
    return (await kosbCall(area, 'get', keys)) || {};
  } catch (_) {
    return {};
  }
}

async function kosbAreaSet(area, obj) {
  try {
    await kosbCall(area, 'set', obj);
    return true;
  } catch (_) {
    return false;
  }
}

// Локальное хранилище (переопределения для сайтов, счётчик, флаг закладок).
async function kosbLocalGet(keys) {
  if (typeof chrome !== 'undefined' && chrome.storage && chrome.storage.local) {
    return kosbAreaGet(chrome.storage.local, keys);
  }
  const result = {};
  try {
    const list = Array.isArray(keys) ? keys : [keys];
    for (const k of list) {
      const raw = localStorage.getItem(k);
      if (raw !== null) result[k] = JSON.parse(raw);
    }
  } catch (_) {}
  return result;
}

async function kosbLocalSet(obj) {
  if (typeof chrome !== 'undefined' && chrome.storage && chrome.storage.local) {
    return kosbAreaSet(chrome.storage.local, obj);
  }
  try {
    for (const [k, v] of Object.entries(obj)) localStorage.setItem(k, JSON.stringify(v));
    return true;
  } catch (_) {
    return false;
  }
}

function kosbNormalizeDomain(input) {
  let v = String(input || '').trim().toLowerCase();
  if (!v) return null;
  v = v.replace(/^[a-z][a-z0-9+.-]*:\/\//, '');
  v = v.split('/')[0].split('?')[0].split('#')[0];
  v = v.replace(/^[^@]*@/, '');
  v = v.replace(/:\d+$/, '');
  v = v.replace(/^\*\./, '').replace(/^\.+/, '').replace(/\.+$/, '');
  if (!v || v.length > 253) return null;
  if (!/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+$/.test(v)) return null;
  return v;
}

function kosbLooksLikeUrl(value) {
  if (/\s/.test(value)) return false;
  if (/^(https?:\/\/|file:\/\/|about:)/i.test(value)) return true;
  if (/^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/|$)/i.test(value)) return true;
  if (/^\d{1,3}(\.\d{1,3}){3}(:\d+)?(\/|$)/.test(value)) return true;
  return /^[^\s/:]+\.[a-z]{2,}(:\d+)?(\/.*)?$/i.test(value);
}

function kosbNormalizeUrl(value) {
  let v = String(value || '').trim();
  if (!v) return null;
  if (!/^[a-z][a-z0-9+.-]*:\/\//i.test(v)) {
    if (/^(localhost|127\.0\.0\.1|\[::1\]|\d{1,3}(\.\d{1,3}){3})(:\d+)?(\/|$)/i.test(v)) v = 'http://' + v;
    else v = 'https://' + v;
  }
  try {
    const u = new URL(v);
    if (u.protocol !== 'http:' && u.protocol !== 'https:') return null;
    return u.href;
  } catch (_) {
    return null;
  }
}

function kosbSanitizeSettings(raw) {
  const src = raw && typeof raw === 'object' ? raw : {};
  const engine = Object.prototype.hasOwnProperty.call(KOSB_ENGINES, src.engine)
    ? src.engine
    : KOSB_DEFAULTS.engine;
  const fontSize = Math.min(24, Math.max(12, Math.round(Number(src.fontSize) || KOSB_DEFAULTS.fontSize)));
  const domains = Array.isArray(src.customBlockDomains)
    ? src.customBlockDomains.map(kosbNormalizeDomain).filter(Boolean)
    : [];
  const dohMode = KOSB_DOH_MODES.includes(src.dohMode) ? src.dohMode : KOSB_DEFAULTS.dohMode;
  const dohProvider = Object.prototype.hasOwnProperty.call(KOSB_DOH_PROVIDERS, src.dohProvider)
    ? src.dohProvider
    : KOSB_DEFAULTS.dohProvider;
  let dohTemplate = String(src.dohTemplate || '').trim().slice(0, 300);
  if (!/^https:\/\/[^\s]+$/i.test(dohTemplate)) dohTemplate = '';
  return {
    engine,
    adblock: src.adblock !== false,
    darkSites: src.darkSites === true,
    readerEnabled: src.readerEnabled !== false,
    fontSize,
    customBlockDomains: [...new Set(domains)].slice(0, 200),
    httpsOnly: src.httpsOnly !== false,
    blockThirdPartyCookies: src.blockThirdPartyCookies !== false,
    fingerprintProtection: src.fingerprintProtection !== false,
    blockDangerousPermissions: src.blockDangerousPermissions !== false,
    blockReferrer: src.blockReferrer !== false,
    clearOnExit: src.clearOnExit === true,
    showPrivacyCounter: src.showPrivacyCounter !== false,
    dohMode,
    dohProvider,
    dohTemplate,
    verticalTabs: src.verticalTabs === true,
    splitView: src.splitView === true,
    omniboxSuggestions: src.omniboxSuggestions !== false
  };
}

// Настройки: основное хранилище local, зеркало в sync (если доступно).
async function kosbSettingsGet() {
  let raw = null;
  if (typeof chrome !== 'undefined' && chrome.storage) {
    if (chrome.storage.local) {
      const res = await kosbAreaGet(chrome.storage.local, KOSB_SETTINGS_KEY);
      if (res && res[KOSB_SETTINGS_KEY] != null) raw = res[KOSB_SETTINGS_KEY];
    }
    if (raw == null && chrome.storage.sync) {
      const res = await kosbAreaGet(chrome.storage.sync, KOSB_SETTINGS_KEY);
      if (res && res[KOSB_SETTINGS_KEY] != null) raw = res[KOSB_SETTINGS_KEY];
    }
  }
  if (raw == null) {
    try {
      const s = localStorage.getItem(KOSB_SETTINGS_KEY);
      if (s) raw = JSON.parse(s);
    } catch (_) {}
  }
  return kosbSanitizeSettings(raw);
}

async function kosbSettingsSet(patch) {
  const current = await kosbSettingsGet();
  const next = kosbSanitizeSettings({ ...current, ...(patch || {}) });
  const obj = { [KOSB_SETTINGS_KEY]: next };
  let ok = false;
  if (typeof chrome !== 'undefined' && chrome.storage) {
    if (chrome.storage.local) ok = await kosbAreaSet(chrome.storage.local, obj);
    if (chrome.storage.sync) await kosbAreaSet(chrome.storage.sync, obj);
  }
  if (!ok) {
    try {
      localStorage.setItem(KOSB_SETTINGS_KEY, JSON.stringify(next));
      ok = true;
    } catch (_) {}
  }
  return next;
}

// При первом запуске наполняем панель закладок стандартными плитками.
async function kosbEnsureDefaultBookmarks() {
  if (typeof chrome === 'undefined' || !chrome.bookmarks) return;
  try {
    const flag = await kosbLocalGet('kosb:seededBookmarks');
    if (flag['kosb:seededBookmarks']) return;
    await kosbLocalSet({ 'kosb:seededBookmarks': true });
    const children = await kosbCall(chrome.bookmarks, 'getChildren', '1');
    if ((children || []).some((c) => c.url)) return;
    for (const tile of KOSB_DEFAULT_TILES) {
      await kosbCall(chrome.bookmarks, 'create', { parentId: '1', title: tile.name, url: tile.url });
    }
  } catch (_) {}
}

function kosbFormatTime(ts) {
  const d = new Date(ts);
  if (Number.isNaN(d.getTime())) return '';
  const now = new Date();
  const pad = (n) => String(n).padStart(2, '0');
  const time = pad(d.getHours()) + ':' + pad(d.getMinutes());
  if (d.toDateString() === now.toDateString()) return 'сегодня, ' + time;
  const yesterday = new Date(now);
  yesterday.setDate(now.getDate() - 1);
  if (d.toDateString() === yesterday.toDateString()) return 'вчера, ' + time;
  return pad(d.getDate()) + '.' + pad(d.getMonth() + 1) + '.' + d.getFullYear() + ', ' + time;
}
