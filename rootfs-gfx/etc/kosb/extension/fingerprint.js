/* ==========================================================================
   kOSb — защита от фингерпринтинга (MAIN world, document_start)
   ==========================================================================
   Подключается фоном через chrome.scripting.registerContentScripts, только
   когда в настройках включена защита. Работает в основном мире страницы,
   иначе подмены не видны скриптам сайта.

   Что делает (аккуратно, без поломки обычных сайтов):
   - canvas: добавляет незаметный детерминированный шум в toDataURL/toBlob/getImageData;
   - WebGL: подменяет vendor/renderer и добавляет шум в маленькие readPixels;
   - аудио: добавляет едва слышимый шум в OfflineAudioContext и AnalyserNode;
   - navigator: подменяет hardwareConcurrency, deviceMemory, webdriver, doNotTrack,
     maxTouchPoints, plugins/mimeTypes, getBattery, enumerateDevices, network info;
   - экран: стандартные width/height/colorDepth; WebGPU: обезличенный GPUAdapterInfo;
   - ClientRects: стабильный субпиксельный шум для getBoundingClientRect/getClientRects;
   - маскирует обёртки под нативные функции (Function.prototype.toString).
   ========================================================================== */

(() => {
  'use strict';

  if (window.__kosbFpInstalled) return;
  try {
    Object.defineProperty(window, '__kosbFpInstalled', {
      value: true,
      enumerable: false,
      configurable: false,
      writable: false
    });
  } catch (_) {}

  // ---------- Детерминированный шум на время жизни страницы ----------
  let seed = 0x9e3779b9;
  try {
    const arr = new Uint32Array(1);
    crypto.getRandomValues(arr);
    seed = arr[0] || seed;
  } catch (_) {}

  function hash32(value) {
    let x = value >>> 0;
    x = Math.imul(x ^ (x >>> 16), 0x45d9f3b);
    x = Math.imul(x ^ (x >>> 16), 0x45d9f3b);
    x ^= x >>> 16;
    return x >>> 0;
  }

  // ---------- Маскировка обёрток под нативные функции ----------
  const nativeToString = Function.prototype.toString;
  const nativeMap = new WeakMap();

  function markNative(fn, name) {
    try {
      nativeMap.set(fn, 'function ' + name + '() { [native code] }');
    } catch (_) {}
    return fn;
  }

  try {
    const wrappedToString = function toString() {
      if (nativeMap.has(this)) return nativeMap.get(this);
      return nativeToString.call(this);
    };
    nativeMap.set(wrappedToString, 'function toString() { [native code] }');
    Function.prototype.toString = wrappedToString;
  } catch (_) {}

  // ---------- Canvas: шум в экспортируемое изображение ----------
  function perturbImageData(data, width, height) {
    let changed = 0;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const i = (y * width + x) * 4;
        if (data[i + 3] === 0) continue;
        const h = hash32(seed ^ Math.imul(x + 1, 73856093) ^ Math.imul(y + 1, 19349663));
        if ((h & 0x3f) !== 0) continue;
        for (let c = 0; c < 3; c++) {
          const delta = ((h >>> (8 + c * 2)) & 1) ? 1 : -1;
          data[i + c] = Math.max(0, Math.min(255, data[i + c] + delta));
        }
        changed++;
      }
    }
    // Для крошечных картинок гарантируем хотя бы один изменённый пиксель.
    if (!changed && width > 0 && height > 0) {
      const x = seed % width;
      const y = (seed >>> 8) % height;
      const i = (y * width + x) * 4;
      if (data[i + 3] !== 0) {
        data[i] = data[i] === 255 ? 254 : data[i] + 1;
      }
    }
  }

  function noisyCanvasCopy(canvas) {
    const w = canvas.width;
    const h = canvas.height;
    if (!w || !h || w * h > 4096 * 4096) return null;
    const copy = document.createElement('canvas');
    copy.width = w;
    copy.height = h;
    const ctx = copy.getContext('2d', { willReadFrequently: true });
    if (!ctx) return null;
    try {
      ctx.drawImage(canvas, 0, 0);
      const image = ctx.getImageData(0, 0, w, h);
      perturbImageData(image.data, w, h);
      ctx.putImageData(image, 0, 0);
      return copy;
    } catch (_) {
      // Испорченный (tainted) canvas — не трогаем, отдаём как есть.
      return null;
    }
  }

  try {
    if (window.HTMLCanvasElement && HTMLCanvasElement.prototype) {
      const origToDataURL = HTMLCanvasElement.prototype.toDataURL;
      const origToBlob = HTMLCanvasElement.prototype.toBlob;

      if (typeof origToDataURL === 'function') {
        const wrappedToDataURL = function toDataURL() {
          try {
            const copy = noisyCanvasCopy(this);
            if (copy) return origToDataURL.apply(copy, arguments);
          } catch (_) {}
          return origToDataURL.apply(this, arguments);
        };
        markNative(wrappedToDataURL, 'toDataURL');
        HTMLCanvasElement.prototype.toDataURL = wrappedToDataURL;
      }

      if (typeof origToBlob === 'function') {
        const wrappedToBlob = function toBlob() {
          try {
            const copy = noisyCanvasCopy(this);
            if (copy) return origToBlob.apply(copy, arguments);
          } catch (_) {}
          return origToBlob.apply(this, arguments);
        };
        markNative(wrappedToBlob, 'toBlob');
        HTMLCanvasElement.prototype.toBlob = wrappedToBlob;
      }
    }
  } catch (_) {}

  // ---------- WebGL: подмена vendor/renderer и шум в readPixels ----------
  function wrapWebGL(proto) {
    if (!proto) return;

    if (typeof proto.getParameter === 'function') {
      const origGetParameter = proto.getParameter;
      const wrappedGetParameter = function getParameter(pname) {
        // UNMASKED_VENDOR_WEBGL / VENDOR и UNMASKED_RENDERER_WEBGL / RENDERER
        if (pname === 37445 || pname === 7936) return 'kOSb';
        if (pname === 37446 || pname === 7937) return 'kOSb Privacy Renderer';
        return origGetParameter.call(this, pname);
      };
      markNative(wrappedGetParameter, 'getParameter');
      proto.getParameter = wrappedGetParameter;
    }

    if (typeof proto.readPixels === 'function') {
      const origReadPixels = proto.readPixels;
      const wrappedReadPixels = function readPixels(x, y, width, height, format, type, pixels) {
        const result = origReadPixels.apply(this, arguments);
        try {
          // Шумим только в маленьких RGBA/UNSIGNED_BYTE-чтениях (типичный фингерпринт).
          if (format === 6408 && type === 5121 && pixels && width > 0 && height > 0 && width * height <= 4096) {
            if (pixels instanceof Uint8Array || pixels instanceof Uint8ClampedArray) {
              for (let i = 0; i < pixels.length; i += 4) {
                const h = hash32(seed ^ Math.imul(i + 1, 2654435761));
                if ((h & 0x3f) === 0) {
                  pixels[i] = Math.max(0, Math.min(255, pixels[i] + ((h & 1) ? 1 : -1)));
                }
              }
            }
          }
        } catch (_) {}
        return result;
      };
      markNative(wrappedReadPixels, 'readPixels');
      proto.readPixels = wrappedReadPixels;
    }
  }

  try {
    if (window.WebGLRenderingContext) wrapWebGL(WebGLRenderingContext.prototype);
    if (window.WebGL2RenderingContext) wrapWebGL(WebGL2RenderingContext.prototype);
  } catch (_) {}

  // ---------- Аудио: шум в OfflineAudioContext и AnalyserNode ----------
  function perturbAudioBuffer(buffer) {
    if (!buffer || typeof buffer.numberOfChannels !== 'number') return;
    for (let ch = 0; ch < buffer.numberOfChannels; ch++) {
      const data = buffer.getChannelData(ch);
      let changed = 0;
      for (let i = 0; i < data.length; i++) {
        const h = hash32(seed ^ Math.imul(i + 1, 2654435761) ^ Math.imul(ch + 1, 40503));
        if ((h & 0x1ff) !== 0) continue;
        const delta = ((h >>> 10) & 1) ? 1e-5 : -1e-5;
        data[i] = Math.max(-1, Math.min(1, data[i] + delta));
        changed++;
      }
      if (!changed && data.length > 0) {
        const i = seed % data.length;
        data[i] = Math.max(-1, Math.min(1, data[i] + 1e-5));
      }
    }
  }

  function wrapOfflineAudioContext(Ctor) {
    if (!Ctor || !Ctor.prototype || typeof Ctor.prototype.startRendering !== 'function') return;
    const origStartRendering = Ctor.prototype.startRendering;
    const wrappedStartRendering = function startRendering() {
      const result = origStartRendering.apply(this, arguments);
      if (result && typeof result.then === 'function') {
        return result.then((buffer) => {
          try { perturbAudioBuffer(buffer); } catch (_) {}
          return buffer;
        });
      }
      return result;
    };
    markNative(wrappedStartRendering, 'startRendering');
    Ctor.prototype.startRendering = wrappedStartRendering;
  }

  try {
    if (window.OfflineAudioContext) wrapOfflineAudioContext(OfflineAudioContext);
    if (window.webkitOfflineAudioContext) wrapOfflineAudioContext(webkitOfflineAudioContext);
  } catch (_) {}

  try {
    if (window.AnalyserNode && AnalyserNode.prototype) {
      for (const method of ['getFloatFrequencyData', 'getByteFrequencyData']) {
        const orig = AnalyserNode.prototype[method];
        if (typeof orig !== 'function') continue;
        const wrapped = function (array) {
          const result = orig.apply(this, arguments);
          try {
            if (array && array.length) {
              for (let i = 0; i < array.length; i++) {
                const h = hash32(seed ^ Math.imul(i + 1, 2654435761));
                if ((h & 0x3f) !== 0) continue;
                if (array instanceof Float32Array) {
                  array[i] += ((h >>> 8) & 1) ? 1e-4 : -1e-4;
                } else if (array instanceof Uint8Array) {
                  array[i] = Math.max(0, Math.min(255, array[i] + (((h >>> 8) & 1) ? 1 : -1)));
                }
              }
            }
          } catch (_) {}
          return result;
        };
        markNative(wrapped, method);
        AnalyserNode.prototype[method] = wrapped;
      }
    }
  } catch (_) {}

  // ---------- Navigator: общие параметры железа ----------
  function spoofGetter(obj, prop, value) {
    try {
      const getter = markNative(function () { return value; }, 'get ' + prop);
      Object.defineProperty(obj, prop, {
        get: getter,
        configurable: true,
        enumerable: true
      });
    } catch (_) {}
  }

  try {
    if (window.Navigator && Navigator.prototype) {
      spoofGetter(Navigator.prototype, 'hardwareConcurrency', 4);
      spoofGetter(Navigator.prototype, 'deviceMemory', 8);
      spoofGetter(Navigator.prototype, 'webdriver', false);
      spoofGetter(Navigator.prototype, 'maxTouchPoints', 0);
      spoofGetter(Navigator.prototype, 'doNotTrack', '1');
    }
  } catch (_) {}

  // ---------- Экран: стандартные размеры и глубина цвета ----------
  try {
    if (window.Screen && Screen.prototype) {
      const sp = Screen.prototype;
      spoofGetter(sp, 'width', 1920);
      spoofGetter(sp, 'height', 1080);
      spoofGetter(sp, 'availWidth', 1920);
      spoofGetter(sp, 'availHeight', 1040);
      spoofGetter(sp, 'availLeft', 0);
      spoofGetter(sp, 'availTop', 0);
      spoofGetter(sp, 'colorDepth', 24);
      spoofGetter(sp, 'pixelDepth', 24);
    }
  } catch (_) {}

  // ---------- Canvas: шум и в getImageData (небольшие чтения) ----------
  try {
    if (window.CanvasRenderingContext2D && CanvasRenderingContext2D.prototype) {
      const origGetImageData = CanvasRenderingContext2D.prototype.getImageData;
      if (typeof origGetImageData === 'function') {
        const wrappedGetImageData = function getImageData(sx, sy, sw, sh) {
          const image = origGetImageData.apply(this, arguments);
          try {
            if (image && image.data && sw > 0 && sh > 0 && sw * sh <= 262144) {
              perturbImageData(image.data, sw, sh);
            }
          } catch (_) {}
          return image;
        };
        markNative(wrappedGetImageData, 'getImageData');
        CanvasRenderingContext2D.prototype.getImageData = wrappedGetImageData;
      }
    }
  } catch (_) {}

  // ---------- navigator.plugins / navigator.mimeTypes ----------
  function makeMimeTypeObject(type, suffixes, description, plugin) {
    let obj;
    try { obj = window.MimeType ? Object.create(MimeType.prototype) : {}; } catch (_) { obj = {}; }
    Object.defineProperties(obj, {
      type: { value: type, enumerable: true },
      suffixes: { value: suffixes, enumerable: true },
      description: { value: description, enumerable: true },
      enabledPlugin: { value: plugin, enumerable: true }
    });
    return obj;
  }

  function buildPluginSet() {
    const names = ['PDF Viewer', 'Chrome PDF Viewer', 'Chromium PDF Viewer', 'Microsoft Edge PDF Viewer', 'WebKit built-in PDF'];
    const plugins = [];
    const mimeTypes = [];
    for (const name of names) {
      let plugin;
      try { plugin = window.Plugin ? Object.create(Plugin.prototype) : {}; } catch (_) { plugin = {}; }
      const mimeA = makeMimeTypeObject('application/pdf', 'pdf', 'Portable Document Format', plugin);
      const mimeB = makeMimeTypeObject('text/pdf', 'pdf', 'Portable Document Format', plugin);
      const entries = [mimeA, mimeB];
      Object.defineProperties(plugin, {
        name: { value: name, enumerable: true },
        filename: { value: 'internal-pdf-viewer', enumerable: true },
        description: { value: 'Portable Document Format', enumerable: true },
        length: { value: entries.length, enumerable: false }
      });
      entries.forEach((m, i) => Object.defineProperty(plugin, i, { value: m, enumerable: true }));
      Object.defineProperty(plugin, 'item', {
        value: markNative(function item(i) { return entries[Number(i)] || null; }, 'item'),
        enumerable: false
      });
      Object.defineProperty(plugin, 'namedItem', {
        value: markNative(function namedItem(n) { return entries.find((m) => m.type === String(n)) || null; }, 'namedItem'),
        enumerable: false
      });
      plugins.push(plugin);
      if (!mimeTypes.some((m) => m.type === mimeA.type)) mimeTypes.push(mimeA);
      if (!mimeTypes.some((m) => m.type === mimeB.type)) mimeTypes.push(mimeB);
    }
    return { plugins, mimeTypes };
  }

  function makeNamedCollection(items, proto, keyName) {
    let col;
    try { col = proto ? Object.create(proto) : {}; } catch (_) { col = {}; }
    items.forEach((item, i) => Object.defineProperty(col, i, { value: item, enumerable: true }));
    items.forEach((item) => {
      const key = item[keyName];
      if (key && !Object.prototype.hasOwnProperty.call(col, key)) {
        Object.defineProperty(col, key, { value: item, enumerable: false });
      }
    });
    Object.defineProperty(col, 'length', { value: items.length, enumerable: false });
    Object.defineProperty(col, 'item', {
      value: markNative(function item(i) { return items[Number(i)] || null; }, 'item'),
      enumerable: false
    });
    Object.defineProperty(col, 'namedItem', {
      value: markNative(function namedItem(n) {
        const key = String(n);
        return items.find((it) => String(it[keyName]) === key) || null;
      }, 'namedItem'),
      enumerable: false
    });
    return col;
  }

  try {
    const set = buildPluginSet();
    const pluginCol = makeNamedCollection(set.plugins, window.PluginArray ? PluginArray.prototype : null, 'name');
    Object.defineProperty(pluginCol, 'refresh', {
      value: markNative(function refresh() {}, 'refresh'),
      enumerable: false
    });
    const mimeCol = makeNamedCollection(set.mimeTypes, window.MimeTypeArray ? MimeTypeArray.prototype : null, 'type');
    if (window.Navigator && Navigator.prototype) {
      spoofGetter(Navigator.prototype, 'plugins', pluginCol);
      spoofGetter(Navigator.prototype, 'mimeTypes', mimeCol);
    }
  } catch (_) {}

  // ---------- Батарея: фиксированное состояние ----------
  try {
    if (window.Navigator && Navigator.prototype && typeof Navigator.prototype.getBattery === 'function') {
      const fakeBattery = {
        charging: true,
        chargingTime: 0,
        dischargingTime: Infinity,
        level: 1,
        onchargingchange: null,
        onchargingtimechange: null,
        ondischargingtimechange: null,
        onlevelchange: null
      };
      fakeBattery.addEventListener = markNative(function addEventListener() {}, 'addEventListener');
      fakeBattery.removeEventListener = markNative(function removeEventListener() {}, 'removeEventListener');
      fakeBattery.dispatchEvent = markNative(function dispatchEvent() { return true; }, 'dispatchEvent');
      const wrappedGetBattery = function getBattery() {
        return Promise.resolve(fakeBattery);
      };
      markNative(wrappedGetBattery, 'getBattery');
      Navigator.prototype.getBattery = wrappedGetBattery;
    }
  } catch (_) {}

  // ---------- Сеть: обезличенные NetworkInformation ----------
  try {
    if (window.NetworkInformation && NetworkInformation.prototype) {
      const np = NetworkInformation.prototype;
      spoofGetter(np, 'effectiveType', '4g');
      spoofGetter(np, 'rtt', 50);
      spoofGetter(np, 'downlink', 10);
      spoofGetter(np, 'saveData', false);
      if ('type' in np) spoofGetter(np, 'type', 'wifi');
    }
  } catch (_) {}

  // ---------- Медиаустройства: фиксированный список ----------
  function makeDeviceInfo(info) {
    let obj;
    try { obj = window.MediaDeviceInfo ? Object.create(MediaDeviceInfo.prototype) : {}; } catch (_) { obj = {}; }
    Object.defineProperties(obj, {
      deviceId: { value: info.deviceId, enumerable: true },
      groupId: { value: info.groupId, enumerable: true },
      kind: { value: info.kind, enumerable: true },
      label: { value: info.label, enumerable: true },
      toJSON: {
        value: markNative(function toJSON() {
          return { deviceId: info.deviceId, groupId: info.groupId, kind: info.kind, label: info.label };
        }, 'toJSON'),
        enumerable: false
      }
    });
    return obj;
  }

  try {
    if (window.MediaDevices && MediaDevices.prototype && typeof MediaDevices.prototype.enumerateDevices === 'function') {
      const wrappedEnumerateDevices = function enumerateDevices() {
        return Promise.resolve([
          makeDeviceInfo({ deviceId: '', groupId: '', kind: 'audioinput', label: '' }),
          makeDeviceInfo({ deviceId: '', groupId: '', kind: 'videoinput', label: '' })
        ]);
      };
      markNative(wrappedEnumerateDevices, 'enumerateDevices');
      MediaDevices.prototype.enumerateDevices = wrappedEnumerateDevices;
    }
  } catch (_) {}

  // ---------- WebGPU: обезличенная информация об адаптере ----------
  try {
    if (window.GPUAdapterInfo && GPUAdapterInfo.prototype) {
      const gp = GPUAdapterInfo.prototype;
      if ('vendor' in gp) spoofGetter(gp, 'vendor', 'kOSb');
      if ('architecture' in gp) spoofGetter(gp, 'architecture', '');
      if ('device' in gp) spoofGetter(gp, 'device', '');
      if ('description' in gp) spoofGetter(gp, 'description', '');
      if ('subgroupMinSize' in gp) spoofGetter(gp, 'subgroupMinSize', 4);
      if ('subgroupMaxSize' in gp) spoofGetter(gp, 'subgroupMaxSize', 32);
    }
  } catch (_) {}

  // ---------- User-Agent Client Hints: стандартные high-entropy значения ----------
  try {
    if (window.NavigatorUAData && NavigatorUAData.prototype && typeof NavigatorUAData.prototype.getHighEntropyValues === 'function') {
      const origHighEntropy = NavigatorUAData.prototype.getHighEntropyValues;
      const wrappedHighEntropy = function getHighEntropyValues(hints) {
        const promise = origHighEntropy.call(this, hints);
        if (!promise || typeof promise.then !== 'function') return promise;
        return promise.then((values) => {
          try {
            const out = { ...values };
            if ('platformVersion' in out) out.platformVersion = '10.0.0';
            if ('uaFullVersion' in out) out.uaFullVersion = '120.0.0.0';
            if ('fullVersionList' in out) out.fullVersionList = [{ brand: 'Chromium', version: '120.0.0.0' }];
            if ('model' in out) out.model = '';
            if ('architecture' in out) out.architecture = 'x86';
            if ('bitness' in out) out.bitness = '64';
            if ('wow64' in out) out.wow64 = false;
            if ('formFactors' in out) out.formFactors = ['Desktop'];
            return out;
          } catch (_) {
            return values;
          }
        });
      };
      markNative(wrappedHighEntropy, 'getHighEntropyValues');
      NavigatorUAData.prototype.getHighEntropyValues = wrappedHighEntropy;
    }
  } catch (_) {}

  // ---------- ClientRects: стабильный субпиксельный шум ----------
  try {
    const rectIds = new WeakMap();
    let rectSeq = 1;
    function rectId(obj) {
      try {
        let id = rectIds.get(obj);
        if (!id) { id = rectSeq++; rectIds.set(obj, id); }
        return id;
      } catch (_) {
        return 1;
      }
    }
    function rectNoise(salt, lane) {
      const h = hash32(seed ^ Math.imul(salt, 2654435761) ^ Math.imul(lane + 1, 2246822519));
      return ((h & 0xffff) / 0xffff - 0.5) * 0.0008;
    }
    function makeNoisyRect(rect, salt) {
      if (!rect) return rect;
      const dx = rectNoise(salt, 0);
      const dy = rectNoise(salt, 1);
      const dw = rectNoise(salt, 2);
      const dh = rectNoise(salt, 3);
      const x = Number(rect.x) + dx;
      const y = Number(rect.y) + dy;
      const width = Math.max(0, Number(rect.width) + dw);
      const height = Math.max(0, Number(rect.height) + dh);
      try {
        if (typeof window.DOMRect === 'function') return new DOMRect(x, y, width, height);
      } catch (_) {}
      return {
        x, y, width, height,
        top: y, left: x, right: x + width, bottom: y + height,
        toJSON() { return { x, y, width, height, top: y, left: x, right: x + width, bottom: y + height }; }
      };
    }
    function wrapRectMethod(proto, method, isList) {
      if (!proto || typeof proto[method] !== 'function') return;
      const orig = proto[method];
      const wrapped = function () {
        const res = orig.apply(this, arguments);
        try {
          const salt = rectId(this);
          if (!isList) return makeNoisyRect(res, salt);
          const out = [];
          for (let i = 0; i < res.length; i++) out.push(makeNoisyRect(res[i], salt + i * 131));
          Object.defineProperty(out, 'item', {
            value: markNative(function item(i) { return this[Number(i)] || null; }, 'item'),
            enumerable: false
          });
          return out;
        } catch (_) {
          return res;
        }
      };
      markNative(wrapped, method);
      proto[method] = wrapped;
    }
    if (window.Element && Element.prototype) {
      wrapRectMethod(Element.prototype, 'getBoundingClientRect', false);
      wrapRectMethod(Element.prototype, 'getClientRects', true);
    }
    if (window.Range && Range.prototype) {
      wrapRectMethod(Range.prototype, 'getBoundingClientRect', false);
      wrapRectMethod(Range.prototype, 'getClientRects', true);
    }
  } catch (_) {}
})();
