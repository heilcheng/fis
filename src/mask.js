// Fingerprint masking, injected into every frame before the page's own scripts.
// It does not hide what a page can measure. It makes the measurements that are
// read back as hashes (canvas, WebGL images, audio) differ per site and per launch,
// so a hash taken on one site does not match the hash taken on another.
// KEY is replaced at launch with a random value that is never stored.
(() => {
  const KEY = "__FIS_KEY__";
  const MODE = __FIS_MODE__;
  // Parts to leave out, for finding which one a site objects to. Empty in normal use.
  const SKIP = "__FIS_SKIP__".split(",");
  let part = "";
  const on = (name) => !SKIP.includes(name);
  let site = "";
  try {
    site = location.hostname.split(".").slice(-2).join(".");
    if (!site && window.parent !== window) site = window.parent.location.hostname.split(".").slice(-2).join(".");
  } catch (e) {}
  let seed = 2166136261;
  for (const c of KEY + "|" + site) {
    seed ^= c.charCodeAt(0);
    seed = Math.imul(seed, 16777619);
  }
  const rand = (n) => {
    let t = (seed + Math.imul(n + 1, 0x9e3779b9)) | 0;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return (t ^ (t >>> 14)) >>> 0;
  };

  // Replaced functions answer toString() as the originals do.
  const originals = new WeakMap();
  const nativeToString = Function.prototype.toString;
  const toString = {
    toString() {
      return nativeToString.call(originals.get(this) || this);
    },
  }.toString;
  originals.set(toString, nativeToString);
  if (on("tostring")) Function.prototype.toString = toString;

  const replace = (proto, name, make) => {
    if (!on(part)) return null;
    try {
      const desc = proto && Object.getOwnPropertyDescriptor(proto, name);
      if (!desc || typeof desc.value !== "function") return null;
      const made = make(desc.value);
      const fn = { [name]: made }[name];
      Object.defineProperty(fn, "length", { value: desc.value.length, configurable: true });
      originals.set(fn, desc.value);
      Object.defineProperty(proto, name, { ...desc, value: fn });
      return desc.value;
    } catch (e) {
      return null;
    }
  };
  const getter = (proto, name, value) => {
    if (!on(part)) return;
    try {
      const desc = proto && Object.getOwnPropertyDescriptor(proto, name);
      if (!desc || !desc.get) return;
      const get = { get [name]() { return typeof value === "function" ? value.call(this, desc.get) : value; } };
      const fn = Object.getOwnPropertyDescriptor(get, name).get;
      originals.set(fn, desc.get);
      Object.defineProperty(proto, name, { ...desc, get: fn });
    } catch (e) {}
  };

  part = "canvas";
  // Canvas: flip the lowest bit of a few pixels, the same ones for this site and launch.
  const speckle = (data) => {
    const pixels = data.length >> 2;
    if (!pixels) return;
    const count = Math.max(6, Math.min(48, pixels >> 9));
    for (let i = 0; i < count; i++) {
      const at = (rand(i) % pixels) << 2;
      data[at + (rand(i + 4096) % 3)] ^= 1;
    }
  };
  const LIMIT = 2_000_000;
  const C2D = window.CanvasRenderingContext2D && CanvasRenderingContext2D.prototype;
  const Canvas = window.HTMLCanvasElement && HTMLCanvasElement.prototype;
  const createElement = Document.prototype.createElement;
  const getContext = Canvas && Canvas.getContext;
  const drawImage = C2D && C2D.drawImage;
  const putImageData = C2D && C2D.putImageData;
  const getImageData = replace(C2D, "getImageData", (orig) => function (...a) {
    const image = orig.apply(this, a);
    try {
      if (image.data.length >> 2 <= LIMIT) speckle(image.data);
    } catch (e) {}
    return image;
  });
  const masked = (canvas) => {
    try {
      const w = canvas.width, h = canvas.height;
      if (!w || !h || w * h > LIMIT || !getImageData) return canvas;
      const copy = createElement.call(document, "canvas");
      copy.width = w;
      copy.height = h;
      const ctx = getContext.call(copy, "2d");
      drawImage.call(ctx, canvas, 0, 0);
      const image = getImageData.call(ctx, 0, 0, w, h);
      speckle(image.data);
      putImageData.call(ctx, image, 0, 0);
      return copy;
    } catch (e) {
      return canvas;
    }
  };
  replace(Canvas, "toDataURL", (orig) => function (...a) {
    return orig.apply(this instanceof HTMLCanvasElement ? masked(this) : this, a);
  });
  replace(Canvas, "toBlob", (orig) => function (...a) {
    return orig.apply(this instanceof HTMLCanvasElement ? masked(this) : this, a);
  });

  // The same for canvases that are not in the page. Code inside a worker is out of reach.
  const OC = window.OffscreenCanvas;
  const O2D = window.OffscreenCanvasRenderingContext2D && OffscreenCanvasRenderingContext2D.prototype;
  const offGet = replace(O2D, "getImageData", (orig) => function (...a) {
    const image = orig.apply(this, a);
    try {
      if (image.data.length >> 2 <= LIMIT) speckle(image.data);
    } catch (e) {}
    return image;
  });
  replace(OC && OC.prototype, "convertToBlob", (orig) => function (...a) {
    try {
      const w = this.width, h = this.height;
      if (w && h && w * h <= LIMIT && offGet) {
        const copy = new OC(w, h);
        const ctx = copy.getContext("2d");
        O2D.drawImage.call(ctx, this, 0, 0);
        const image = offGet.call(ctx, 0, 0, w, h);
        speckle(image.data);
        O2D.putImageData.call(ctx, image, 0, 0);
        return orig.apply(copy, a);
      }
    } catch (e) {}
    return orig.apply(this, a);
  });

  part = "webgl";
  // WebGL: the graphics card's name, and pixels read straight from the buffer.
  for (const GL of [window.WebGLRenderingContext, window.WebGL2RenderingContext]) {
    const proto = GL && GL.prototype;
    replace(proto, "getParameter", (orig) => function (p) {
      if (p === 37445) return "Apple Inc.";
      if (p === 37446) return "Apple GPU";
      return orig.call(this, p);
    });
    replace(proto, "readPixels", (orig) => function (...a) {
      const out = orig.apply(this, a);
      try {
        const data = a[6];
        if (data && data.length && data.length >> 2 <= LIMIT && data.BYTES_PER_ELEMENT === 1) speckle(data);
      } catch (e) {}
      return out;
    });
  }

  part = "audio";
  // Audio: nudge a few samples of each buffer once.
  const nudged = new WeakMap();
  const AB = window.AudioBuffer && AudioBuffer.prototype;
  const nudge = (buffer, channel, data) => {
    let done = nudged.get(buffer);
    if (!done) nudged.set(buffer, (done = new Set()));
    if (done.has(channel) || !data.length) return;
    done.add(channel);
    const count = Math.min(64, data.length);
    for (let i = 0; i < count; i++) {
      const at = rand(i + 8192 + channel) % data.length;
      data[at] *= 1 + ((rand(i + 12288) % 200) - 100) * 1e-8;
    }
  };
  const getChannelData = replace(AB, "getChannelData", (orig) => function (channel) {
    const data = orig.call(this, channel);
    try { nudge(this, channel, data); } catch (e) {}
    return data;
  });
  replace(AB, "copyFromChannel", (orig) => function (...a) {
    try { if (getChannelData) nudge(this, a[1], getChannelData.call(this, a[1])); } catch (e) {}
    return orig.apply(this, a);
  });
  const AN = window.AnalyserNode && AnalyserNode.prototype;
  replace(AN, "getFloatFrequencyData", (orig) => function (array) {
    orig.call(this, array);
    try {
      for (let i = 0; i < array.length; i += 7) array[i] += ((rand(i + 16384) % 200) - 100) * 1e-6;
    } catch (e) {}
  });

  part = "cores";
  // Eight, the most common answer, for every page: a varied count was itself rare.
  getter(window.Navigator && Navigator.prototype, "hardwareConcurrency", 8);
  part = "plugins";
  // Plugin file names vary by site, so they cannot join visits up.
  let token = "";
  for (let i = 0; i < 32; i++) token += String.fromCharCode(97 + (rand(24576 + i) % 16));
  getter(window.Plugin && Plugin.prototype, "filename", token);

  if (MODE < 2) return;
  part = "screen";
  // Private only: one screen size and one time zone for everybody.

  const big = () => window.innerWidth > 1440 || window.innerHeight > 900;
  const S = window.Screen && Screen.prototype;
  getter(S, "width", () => (big() ? 1920 : 1440));
  getter(S, "height", () => (big() ? 1080 : 900));
  getter(S, "availWidth", () => (big() ? 1920 : 1440));
  getter(S, "availHeight", () => (big() ? 1080 : 900));
  getter(S, "availLeft", 0);
  getter(S, "availTop", 0);
  getter(S, "colorDepth", 24);
  getter(S, "pixelDepth", 24);
  for (const name of ["screenX", "screenY", "screenLeft", "screenTop"]) getter(window, name, 0);
  getter(window, "outerWidth", () => window.innerWidth);
  getter(window, "outerHeight", () => window.innerHeight);

  part = "devices";
  // Before a site is allowed the camera or microphone, it sees the devices a typical
  // laptop has, one microphone and one camera, whatever is really attached.
  const MD = window.MediaDevices && MediaDevices.prototype;
  if (MD && window.MediaDeviceInfo) replace(MD, "enumerateDevices", (orig) => function () {
    return orig.call(this).then((list) => {
      if (list.some((d) => d.label)) return list;
      const fake = (kind) => {
        const d = Object.create(MediaDeviceInfo.prototype);
        for (const [k, v] of Object.entries({ deviceId: "", kind, label: "", groupId: "" })) Object.defineProperty(d, k, { value: v, enumerable: false });
        Object.defineProperty(d, "toJSON", { value: () => ({ deviceId: "", kind, label: "", groupId: "" }), enumerable: false });
        return d;
      };
      const pick = (kind) => list.find((d) => d.kind === kind) || fake(kind);
      return [pick("audioinput"), pick("videoinput")];
    });
  });

  part = "media";
  // Questions about the device's size get answers from the same made-up screen.
  const deviceQuery = /\(\s*(min-|max-)?device-(width|height)\s*:\s*([\d.]+)px\s*\)/gi;
  replace(window, "matchMedia", (orig) => function (query) {
    const text = String(query);
    deviceQuery.lastIndex = 0;
    if (!deviceQuery.test(text)) return orig.call(this, query);
    deviceQuery.lastIndex = 0;
    const answered = text.replace(deviceQuery, (_, bound, side, n) => {
      const size = side.toLowerCase() === "width" ? (big() ? 1920 : 1440) : big() ? 1080 : 900;
      const asked = parseFloat(n);
      const yes = !bound ? size === asked : bound.toLowerCase() === "min-" ? size >= asked : size <= asked;
      return yes ? "(min-width: 0px)" : "(max-width: 0px) and (min-width: 1px)";
    });
    const list = orig.call(this, answered);
    try {
      Object.defineProperty(list, "media", { value: text, configurable: true });
    } catch (e) {}
    return list;
  });

  part = "zone";
  // Time zone: local time reads as UTC.
  const D = Date.prototype;
  const NativeDate = Date;
  replace(D, "getTimezoneOffset", () => function () {
    return isNaN(this.getTime()) ? NaN : 0;
  });
  for (const part of ["FullYear", "Month", "Date", "Day", "Hours", "Minutes", "Seconds", "Milliseconds"]) {
    const utc = D["getUTC" + part];
    replace(D, "get" + part, () => function () { return utc.call(this); });
    const set = D["setUTC" + part];
    if (set) replace(D, "set" + part, () => function (...a) { return set.apply(this, a); });
  }
  part = "datetext";
  const days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const two = (n) => String(n).padStart(2, "0");
  const dateText = (d) => {
    const y = d.getUTCFullYear();
    return `${days[d.getUTCDay()]} ${months[d.getUTCMonth()]} ${two(d.getUTCDate())} ${y < 0 ? "-" : ""}${String(Math.abs(y)).padStart(4, "0")}`;
  };
  const timeText = (d) =>
    `${two(d.getUTCHours())}:${two(d.getUTCMinutes())}:${two(d.getUTCSeconds())} GMT+0000 (Coordinated Universal Time)`;
  const valid = (d) => !isNaN(NativeDate.prototype.getTime.call(d));
  replace(D, "toString", () => function () { return valid(this) ? `${dateText(this)} ${timeText(this)}` : "Invalid Date"; });
  replace(D, "toDateString", () => function () { return valid(this) ? dateText(this) : "Invalid Date"; });
  replace(D, "toTimeString", () => function () { return valid(this) ? timeText(this) : "Invalid Date"; });
  part = "locale";
  const zoned = (options) => {
    if (options === undefined || options === null) return { timeZone: "UTC" };
    if (typeof options !== "object" || options.timeZone !== undefined) return options;
    return { ...options, timeZone: "UTC" };
  };
  for (const name of ["toLocaleString", "toLocaleDateString", "toLocaleTimeString"]) {
    replace(D, name, (orig) => function (locales, options) { return orig.call(this, locales, zoned(options)); });
  }
  if (on("intl")) try {
    const NativeFormat = Intl.DateTimeFormat;
    const Format = new Proxy(NativeFormat, {
      construct: (target, a, fresh) => Reflect.construct(target, [a[0], zoned(a[1])], fresh === Format ? target : fresh),
      apply: (target, self, a) => target(a[0], zoned(a[1])),
    });
    NativeFormat.prototype.constructor = Format;
    Intl.DateTimeFormat = Format;
  } catch (e) {}
  // Dates built from local parts, or parsed from text without a zone, are read as UTC.
  const hasZone = /(Z|GMT|UTC|[+-]\d\d:?\d\d)\s*(\([^)]*\))?\s*$/i;
  const dateOnly = /^\s*\d{4}(-\d\d(-\d\d)?)?\s*$/;
  const parse = (text) => {
    if (typeof text !== "string" || hasZone.test(text) || dateOnly.test(text)) return NativeDate.parse(text);
    const iso = /^\s*\d{4}-\d\d-\d\dT[\d:.]+\s*$/.test(text);
    const moved = NativeDate.parse(iso ? text.trim() + "Z" : text + " UTC");
    return isNaN(moved) ? NativeDate.parse(text) : moved;
  };
  if (on("dateproxy")) try {
    const Fake = new Proxy(NativeDate, {
      construct: (target, a, fresh) => {
        const to = fresh === Fake ? target : fresh;
        if (a.length >= 2) return Reflect.construct(target, [NativeDate.UTC(...a)], to);
        if (a.length === 1 && typeof a[0] === "string") return Reflect.construct(target, [parse(a[0])], to);
        return Reflect.construct(target, a, to);
      },
      apply: () => new Fake().toString(),
      get: (target, key) => (key === "parse" ? fakeParse : Reflect.get(target, key)),
    });
    const fakeParse = { parse(text) { return parse(String(text)); } }.parse;
    originals.set(fakeParse, NativeDate.parse);
    D.constructor = Fake;
    window.Date = Fake;
  } catch (e) {}
})();
