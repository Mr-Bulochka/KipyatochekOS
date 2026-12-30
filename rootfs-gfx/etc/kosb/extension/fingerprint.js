/* ==========================================================================
   kOSb — защита от фингерпринтинга (MAIN world, document_start)
   ==========================================================================
   Подключается фоном через chrome.scripting.registerContentScripts, только
   когда в настройках включена защита. Работает в основном мире страницы,
   иначе подмены не видны скриптам сайта.

   Что делает (аккуратно, без поломки обычных сайтов):
   - canvas: добавляет незаметный детерминированный шум в toDataURL/toBlob;
   - WebGL: подменяет vendor/renderer и добавляет шум в маленькие readPixels;
   - аудио: добавляет едва слышимый шум в OfflineAudioContext и AnalyserNode;
   - navigator: подменяет hardwareConcurrency, deviceMemory, webdriver;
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
      Object.defineProperty(obj, prop, {
        get: () => value,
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
    }
  } catch (_) {}
})();
