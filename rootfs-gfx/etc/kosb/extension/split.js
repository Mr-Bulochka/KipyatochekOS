/* ==========================================================================
   kOSb — сплит-вью: две страницы рядом в одном окне (iframe)
   ==========================================================================
   URL можно передать параметрами: split.html?left=https://…&right=https://…
   ========================================================================== */
(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const leftInput = $('url-left');
  const rightInput = $('url-right');
  const leftFrame = $('frame-left');
  const rightFrame = $('frame-right');

  let settings = { ...KOSB_DEFAULTS };

  function resolveUrl(value) {
    const v = String(value || '').trim();
    if (!v) return '';
    if (/^(https?:\/\/|file:\/\/|about:)/i.test(v)) return v;
    if (kosbLooksLikeUrl(v)) {
      const url = kosbNormalizeUrl(v);
      if (url) return url;
    }
    const engine = KOSB_ENGINES[settings.engine] || KOSB_ENGINES.ddg;
    return engine.url + encodeURIComponent(v);
  }

  function updateQuery() {
    try {
      const params = new URLSearchParams(location.search);
      params.set('left', leftFrame.src || '');
      params.set('right', rightFrame.src || '');
      history.replaceState(null, '', location.pathname + '?' + params.toString());
    } catch (_) {}
  }

  function setPane(side, value, update) {
    const input = side === 'left' ? leftInput : rightInput;
    const frame = side === 'left' ? leftFrame : rightFrame;
    const url = resolveUrl(value);
    if (!url) return;
    input.value = url;
    frame.src = url;
    if (update) updateQuery();
  }

  function openExternal(side) {
    const frame = side === 'left' ? leftFrame : rightFrame;
    const url = frame.src;
    if (!url || url === 'about:blank') return;
    if (typeof chrome !== 'undefined' && chrome.tabs && chrome.tabs.create) {
      chrome.tabs.create({ url, active: true });
    } else {
      window.open(url, '_blank', 'noopener');
    }
  }

  $('form-left').addEventListener('submit', (e) => {
    e.preventDefault();
    setPane('left', leftInput.value, true);
  });
  $('form-right').addEventListener('submit', (e) => {
    e.preventDefault();
    setPane('right', rightInput.value, true);
  });
  $('ext-left').addEventListener('click', () => openExternal('left'));
  $('ext-right').addEventListener('click', () => openExternal('right'));

  $('split-swap').addEventListener('click', () => {
    const leftUrl = leftFrame.src;
    const rightUrl = rightFrame.src;
    const leftText = leftInput.value;
    const rightText = rightInput.value;
    leftInput.value = rightText;
    rightInput.value = leftText;
    leftFrame.src = rightUrl;
    rightFrame.src = leftUrl;
    updateQuery();
  });

  async function init() {
    settings = await kosbSettingsGet();
    const params = new URLSearchParams(location.search);
    const left = params.get('left') || 'https://duckduckgo.com/';
    const right = params.get('right') || 'https://example.com/';
    setPane('left', left, false);
    setPane('right', right, false);
    updateQuery();
  }

  init();
})();
