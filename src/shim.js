// fis extension compatibility shim. Runs at document start on extension pages only.
// WebKit does not implement every WebExtension namespace. Extensions built for Firefox
// or Chrome often touch those namespaces while starting and crash on the first miss.
// Each missing namespace becomes an inert stand-in: events never fire, calls resolve
// with nothing. Namespaces WebKit does provide are left alone.
(() => {
  const roots = [globalThis.browser, globalThis.chrome].filter(Boolean);
  if (!roots.length) return;
  const event = () => ({ addListener() {}, removeListener() {}, hasListener: () => false, hasListeners: () => false });
  const settle = (args, value) => {
    const last = args[args.length - 1];
    if (typeof last === "function") { try { last(value); } catch (_) {} }
    return Promise.resolve(value);
  };
  // A callable that also answers any property, so chains like a.b.c.get() keep working.
  const inert = (answer) => new Proxy(function () {}, {
    get(_, key) {
      if (key === "then" || typeof key === "symbol") return undefined;
      if (/^on[A-Z]/.test(key)) return event();
      return inert(answer);
    },
    apply: (_, __, args) => settle(args, answer ? answer() : undefined),
  });
  const known = {
    idle: () => ({ queryState: (...a) => settle(a, "active"), setDetectionInterval() {}, onStateChanged: event() }),
    management: (root) => ({
      getSelf: (...a) => settle(a, { id: root.runtime && root.runtime.id, installType: "normal", enabled: true, type: "extension" }),
      getAll: (...a) => settle(a, []),
      onInstalled: event(), onUninstalled: event(), onEnabled: event(), onDisabled: event(),
    }),
    privacy: () => inert(() => ({ value: undefined, levelOfControl: "not_controllable" })),
  };
  const wanted = ["notifications", "idle", "management", "privacy", "downloads", "cookies", "menus", "contextMenus", "sidebarAction", "sidePanel", "offscreen", "webRequest", "declarativeNetRequest", "identity", "browsingData", "topSites", "history", "bookmarks"];
  const added = [];
  for (const root of roots) {
    if (!root.action && root.browserAction) { try { root.action = root.browserAction; } catch (_) {} }
    if (!root.browserAction && root.action) { try { root.browserAction = root.action; } catch (_) {} }
    for (const name of wanted) {
      if (root[name]) continue;
      try {
        Object.defineProperty(root, name, { value: known[name] ? known[name](root) : inert(), configurable: true, enumerable: false });
        if (!added.includes(name)) added.push(name);
      } catch (_) {}
    }
  }
  // Namespaces WebKit has, with events it leaves out. Listeners register and never fire.
  const events = {
    webNavigation: ["onCreatedNavigationTarget", "onReferenceFragmentUpdated", "onTabReplaced", "onHistoryStateUpdated", "onBeforeNavigate", "onCommitted", "onDOMContentLoaded", "onCompleted", "onErrorOccurred"],
    tabs: ["onZoomChange", "onHighlighted", "onAttached", "onDetached", "onMoved", "onReplaced", "onActivated", "onCreated", "onRemoved", "onUpdated"],
    windows: ["onBoundsChanged", "onCreated", "onRemoved", "onFocusChanged"],
    runtime: ["onSuspend", "onSuspendCanceled", "onUpdateAvailable", "onBrowserUpdateAvailable", "onRestartRequired", "onConnectExternal", "onMessageExternal", "onConnectNative", "onStartup", "onInstalled"],
    webRequest: ["onAuthRequired", "onBeforeRequest", "onBeforeSendHeaders", "onSendHeaders", "onHeadersReceived", "onBeforeRedirect", "onResponseStarted", "onCompleted", "onErrorOccurred"],
    storage: ["onChanged"],
    commands: ["onCommand", "onChanged"],
    permissions: ["onAdded", "onRemoved"],
    alarms: ["onAlarm"],
    contextMenus: ["onClicked", "onShown", "onHidden"],
    action: ["onClicked", "onUserSettingsChanged"],
    browserAction: ["onClicked"],
    scripting: [],
  };
  // With FIS_DEBUG=1 the host sets __fisDebug. Page logs and calls to the tab, window
  // and toolbar APIs are then echoed to the host's stderr.
  const debug = !!globalThis.__fisDebug;
  const show = (x) => { try { return typeof x === "string" ? x : x instanceof Error ? x.message + " " + (x.stack || "").slice(0, 200) : JSON.stringify(x); } catch (_) { return String(x); } };
  const tell = (text) => { try { roots[0].runtime.sendNativeMessage("fis.debug", { page: location.pathname, text: String(text).slice(0, 500) }).catch(() => {}); } catch (_) {} };
  const watched = ["tabs", "windows", "browserAction", "action"];
  // The globals must stay WebKit's own objects: it delivers events through them, and a
  // wrapper cuts background pages off from every event. Missing events are added to the
  // namespace itself, or to its class prototype when WebKit returns a fresh object per access.
  for (const root of globalThis.__fisNoWrap ? [] : roots) {
    for (const [space, names] of Object.entries(events)) {
      for (const name of names) {
        const target = root[space];
        if (!target || target[name]) continue;
        const stand = event();
        // The prototype first: WebKit rebuilds namespace objects, and only the class survives.
        const proto = Object.getPrototypeOf(target);
        const shared = proto && proto !== Object.prototype && proto !== Function.prototype;
        if (shared) {
          try { Object.defineProperty(proto, name, { get: () => stand, configurable: true }); } catch (_) {}
        }
        if (!root[space][name]) {
          try { Object.defineProperty(target, name, { value: stand, configurable: true }); } catch (_) {}
        }
        added.push(space + "." + name + (root[space][name] ? (shared ? "" : ":own") : ":unfilled"));
      }
    }
  }
  // WebKit's namespaces are fixed objects rebuilt on access, so the patch above often does
  // not stick. `chrome` is therefore replaced by a wrapper that fills the gaps. `browser`
  // must stay WebKit's own object: events are delivered through it, and wrapping it too
  // cuts background pages off from every event.
  for (const name of globalThis.__fisNoWrap ? [] : ["chrome"]) {
    const root = globalThis[name];
    if (!root) continue;
    const spaces = {};
    const fill = (target, names) => {
      const spare = {};
      return new Proxy(target, {
        get(_, key) {
          const value = target[key];
          if (value !== undefined) return typeof value === "function" ? value.bind(target) : value;
          return names.includes(key) ? (spare[key] ||= event()) : undefined;
        },
      });
    };
    const outer = new Proxy(root, {
      get(_, key) {
        const value = root[key];
        if (wanted.includes(key)) return value;
        if (value && typeof key === "string" && events[key]) {
          const missing = events[key].filter((item) => !value[item]);
          return missing.length ? (spaces[key] ||= fill(value, missing)) : value;
        }
        return typeof value === "function" ? value.bind(root) : value;
      },
    });
    try { Object.defineProperty(globalThis, name, { value: outer, configurable: true, writable: true }); added.push(name + ":wrapped"); } catch (_) { added.push(name + ":fixed"); }
  }
  if (debug) {
    // Call tracing for compatibility work, on the same terms: patch in place, never wrap.
    for (const space of watched) {
      const target = roots[0][space];
      const proto = target && Object.getPrototypeOf(target);
      if (!proto || proto === Object.prototype) continue;
      for (const key of Object.getOwnPropertyNames(proto)) {
        const original = (() => { try { return target[key]; } catch (_) { return undefined; } })();
        if (typeof original !== "function" || key === "constructor") continue;
        try {
          Object.defineProperty(proto, key, { configurable: true, value: function (...args) {
            tell("call " + space + "." + key + " " + show(args.filter((a) => typeof a !== "function")));
            const result = original.apply(this, args);
            if (result && result.then) result.then((r) => tell("ok " + space + "." + key + " " + (show(r) || "").slice(0, 160)), (e) => tell("fail " + space + "." + key + " " + show(e)));
            return result;
          } });
        } catch (_) {}
      }
    }
  }
  globalThis.__fisShim = added;
  if (debug) {
    addEventListener("error", (e) => tell("E: " + e.message + " @" + (e.filename || "").split("/").pop() + ":" + e.lineno));
    addEventListener("unhandledrejection", (e) => tell("R: " + show(e.reason)));
    for (const level of ["error", "warn", "info"]) {
      const original = console[level];
      console[level] = (...args) => { tell(level + ": " + args.map(show).join(" ")); original.apply(console, args); };
    }
    const bar = roots[0].browserAction || roots[0].action;
    if (bar && bar.onClicked) bar.onClicked.addListener(() => tell("toolbar click delivered"));
    tell("shim " + added.join(","));
  }
})();
