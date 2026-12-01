// Reading mode page script. It runs only inside fis's reader view, in its own content
// world, and talks to the browser through the one message handler registered there.
// Every message is a JSON string. Text from the article is only ever set with textContent.
(function () {
  "use strict";
  var D = document, body = D.body;
  var handler = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.fisReader;
  function post(o) { if (handler) handler.postMessage(JSON.stringify(o)); }
  function $(id) { return D.getElementById(id); }
  function el(tag, cls, text) {
    var e = D.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }
  var COLOURS = ["yellow", "green", "blue", "pink"];
  var SIZES = [15, 17, 19, 21, 23, 26, 30], WIDTHS = [30, 36, 46], THEMES = ["paper", "sepia", "night"];
  var url = body.dataset.url || "";

  function markdown(items, title) {
    var out = [];
    if (title) out.push("# " + title);
    if (url) out.push(url);
    items.forEach(function (h) {
      out.push("> " + h.quote.replace(/\n+/g, " "));
      if (h.note) out.push(h.note);
    });
    return out.join("\n\n") + "\n";
  }
  function readHighlights() {
    try {
      var list = JSON.parse($("hl").textContent || "[]");
      return Array.isArray(list) ? list : [];
    } catch (e) { return []; }
  }

  // ---- The page listing every highlight ----
  if (body.dataset.mode === "all") {
    var all = [];
    D.querySelectorAll("[data-open]").forEach(function (b) {
      b.addEventListener("click", function () { post({t: "open", url: b.dataset.open}); });
    });
    var copyAll = $("copyall");
    if (copyAll) copyAll.addEventListener("click", function () {
      var parts = [];
      D.querySelectorAll("section[data-page]").forEach(function (s) {
        var items = [];
        s.querySelectorAll(".item").forEach(function (i) {
          items.push({quote: i.querySelector(".q").textContent, note: (i.querySelector(".n") || {}).textContent || ""});
        });
        url = s.dataset.page;
        parts.push(markdown(items, ""));
      });
      post({t: "copy", text: parts.join("\n")});
      copyAll.textContent = "Copied";
    });
    return;
  }

  // ---- Reader ----
  var root = $("body");
  if (!root) return;
  var pref = {size: +body.dataset.size || 0, theme: +body.dataset.theme || 0, width: +body.dataset.width || 0};
  var hls = [];          // {id, quote, prefix, suffix, colour, note, found}
  var pending = {};      // token -> {colour, note, open}
  var token = 0;

  function applyPrefs() {
    body.dataset.theme = THEMES[pref.theme] || "paper";
    body.style.setProperty("--fs", SIZES[pref.size] + "px");
    body.style.setProperty("--w", WIDTHS[pref.width] + "em");
    D.querySelectorAll("#bar .theme").forEach(function (b) { b.classList.toggle("on", +b.dataset.t === pref.theme); });
  }
  function setPref(key, value) {
    var limit = {size: SIZES.length, theme: THEMES.length, width: WIDTHS.length}[key];
    value = Math.max(0, Math.min(limit - 1, value));
    if (pref[key] === value) return;
    pref[key] = value;
    applyPrefs();
    post({t: "pref", key: key, value: value});
  }

  // Text of the article as one string, with each text node's start offset in it.
  function flat() {
    var walker = D.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
    var nodes = [], offs = [], s = "", n;
    while ((n = walker.nextNode())) { nodes.push(n); offs.push(s.length); s += n.nodeValue; }
    return {nodes: nodes, offs: offs, s: s};
  }
  function offsetAt(f, node, off) {
    if (node.nodeType === 3) {
      var i = f.nodes.indexOf(node);
      return i < 0 ? -1 : f.offs[i] + off;
    }
    var ref = node.childNodes[off];
    for (var k = 0; k < f.nodes.length; k++) {
      var n = f.nodes[k];
      if (ref) {
        if (ref === n || ref.contains(n) || (ref.compareDocumentPosition(n) & 4)) return f.offs[k];
      } else if (!node.contains(n) && (node.compareDocumentPosition(n) & 4)) {
        return f.offs[k];
      }
    }
    return f.s.length;
  }
  // Wrap characters a..b in marks, one per text node. Returns the marks.
  function wrap(a, b, h) {
    var f = flat(), marks = [];
    for (var i = 0; i < f.nodes.length; i++) {
      var n = f.nodes[i], start = f.offs[i], end = start + n.nodeValue.length;
      if (end <= a || start >= b) continue;
      var from = Math.max(a, start) - start, to = Math.min(b, end) - start;
      if (to < n.nodeValue.length) n.splitText(to);
      var mid = from > 0 ? n.splitText(from) : n;
      var m = D.createElement("mark");
      m.className = "hl " + h.colour + (h.note ? " noted" : "");
      if (h.id) m.dataset.id = h.id;
      if (h.ref) m.dataset.ref = h.ref;
      mid.parentNode.insertBefore(m, mid);
      m.appendChild(mid);
      marks.push(m);
    }
    return marks;
  }
  function marksOf(h) {
    var q = h.id ? 'mark[data-id="' + h.id + '"]' : 'mark[data-ref="' + h.ref + '"]';
    return Array.prototype.slice.call(root.querySelectorAll(q));
  }
  function unwrap(h) {
    marksOf(h).forEach(function (m) {
      var p = m.parentNode;
      while (m.firstChild) p.insertBefore(m.firstChild, m);
      p.removeChild(m);
      p.normalize();
    });
  }
  function commonEnd(a, b) { var n = 0; while (n < a.length && n < b.length && a[a.length - 1 - n] === b[b.length - 1 - n]) n++; return n; }
  function commonStart(a, b) { var n = 0; while (n < a.length && n < b.length && a[n] === b[n]) n++; return n; }
  // Find a stored quote again: every place it occurs is scored by how much of the
  // saved text before and after it still matches.
  function locate(f, h) {
    var best = -1, bestScore = -1, i = -1, full = h.prefix.length + h.suffix.length;
    while (h.quote && (i = f.s.indexOf(h.quote, i + 1)) >= 0) {
      var before = f.s.slice(Math.max(0, i - h.prefix.length), i);
      var after = f.s.slice(i + h.quote.length, i + h.quote.length + h.suffix.length);
      var score = commonEnd(before, h.prefix) + commonStart(after, h.suffix);
      if (score > bestScore) { bestScore = score; best = i; }
      if (score === full) break;
    }
    return best;
  }
  function place(h) {
    var f = flat(), at = locate(f, h);
    h.found = at >= 0;
    if (h.found) wrap(at, at + h.quote.length, h);
  }

  // ---- Selection menu ----
  var sel = $("sel"), ed = $("ed"), nb = $("nb"), bar = $("bar");
  function selection() {
    var s = getSelection();
    if (!s || !s.rangeCount || s.isCollapsed) return null;
    var r = s.getRangeAt(0);
    if (!root.contains(r.commonAncestorContainer)) return null;
    var f = flat(), a = offsetAt(f, r.startContainer, r.startOffset), b = offsetAt(f, r.endContainer, r.endOffset);
    if (a < 0 || b < 0 || b <= a) return null;
    while (a < b && /\s/.test(f.s[a])) a++;
    while (b > a && /\s/.test(f.s[b - 1])) b--;
    if (b - a < 1) return null;
    return {a: a, b: b, f: f, rect: r.getBoundingClientRect()};
  }
  function hide(e) { e.style.display = "none"; }
  function placeNear(e, rect, w) {
    e.style.display = "flex";
    var x = Math.max(8, Math.min(innerWidth - (w || e.offsetWidth) - 8, rect.left + rect.width / 2 - (w || e.offsetWidth) / 2));
    var y = rect.top - e.offsetHeight - 10;
    if (y < 8) y = rect.bottom + 10;
    e.style.left = x + "px";
    e.style.top = Math.max(8, Math.min(innerHeight - e.offsetHeight - 8, y)) + "px";
  }
  function showMenu() {
    var s = selection();
    if (!s || s.b - s.a > 2000) return hide(sel);
    placeNear(sel, s.rect);
  }
  var menuTimer = 0;
  D.addEventListener("selectionchange", function () {
    clearTimeout(menuTimer);
    menuTimer = setTimeout(function () { if (ed.style.display !== "flex") showMenu(); }, 180);
  });
  sel.addEventListener("mousedown", function (e) { e.preventDefault(); });
  sel.addEventListener("click", function (e) {
    var b = e.target.closest("button");
    if (!b) return;
    create(b.dataset.c || "yellow", b.dataset.c ? false : true);
  });
  function create(colour, openNote) {
    var s = selection();
    if (!s || s.b - s.a > 2000) return hide(sel);
    var f = s.f;
    var h = {id: 0, ref: ++token, quote: f.s.slice(s.a, s.b), prefix: f.s.slice(Math.max(0, s.a - 40), s.a), suffix: f.s.slice(s.b, s.b + 40), colour: colour, note: "", found: true};
    wrap(s.a, s.b, h);
    pending[h.ref] = {h: h, open: openNote};
    hls.push(h);
    getSelection().removeAllRanges();
    hide(sel);
    post({t: "add", token: h.ref, quote: h.quote, prefix: h.prefix, suffix: h.suffix, colour: colour, note: ""});
  }
  // The browser answers each add with the new id, or with 0 when it could not save.
  window.fisAck = function (ref, id) {
    var p = pending[ref];
    if (!p) return;
    delete pending[ref];
    var h = p.h;
    if (!id) {
      unwrap(h);
      hls.splice(hls.indexOf(h), 1);
      return;
    }
    marksOf(h).forEach(function (m) { m.dataset.id = id; delete m.dataset.ref; });
    h.id = id;
    renderNotebook();
    if (p.open) {
      var m = marksOf(h)[0];
      if (m) openEditor(h, m);
    }
  };

  // ---- Highlight editor ----
  var editing = null, saveTimer = 0;
  var edDots = ed.querySelector(".dots"), edText = ed.querySelector("textarea");
  function paintDots() {
    edDots.querySelectorAll(".dot").forEach(function (d) { d.classList.toggle("on", editing && d.dataset.c === editing.colour); });
  }
  function openEditor(h, mark) {
    saveNote();
    editing = h;
    edText.value = h.note;
    paintDots();
    hide(sel);
    placeNear(ed, mark.getBoundingClientRect(), 260);
    ed.style.display = "flex";
    placeNear(ed, mark.getBoundingClientRect(), 260);
    edText.focus();
  }
  function closeEditor() {
    saveNote();
    editing = null;
    hide(ed);
  }
  function saveNote() {
    clearTimeout(saveTimer);
    if (!editing || !editing.id) return;
    var text = edText.value.slice(0, 10000);
    if (text === editing.note) return;
    editing.note = text;
    marksOf(editing).forEach(function (m) { m.classList.toggle("noted", !!text); });
    post({t: "update", id: editing.id, note: text});
    renderNotebook();
  }
  edText.addEventListener("input", function () { clearTimeout(saveTimer); saveTimer = setTimeout(saveNote, 600); });
  edDots.addEventListener("click", function (e) {
    var d = e.target.closest(".dot");
    if (!d || !editing || COLOURS.indexOf(d.dataset.c) < 0) return;
    editing.colour = d.dataset.c;
    marksOf(editing).forEach(function (m) {
      m.className = "hl " + editing.colour + (editing.note ? " noted" : "");
    });
    paintDots();
    post({t: "update", id: editing.id, colour: editing.colour});
    renderNotebook();
  });
  $("ed-remove").addEventListener("click", function () {
    var h = editing;
    if (!h) return;
    editing = null;
    hide(ed);
    unwrap(h);
    hls.splice(hls.indexOf(h), 1);
    post({t: "delete", id: h.id});
    renderNotebook();
  });
  $("ed-done").addEventListener("click", closeEditor);
  root.addEventListener("click", function (e) {
    var m = e.target.closest && e.target.closest("mark.hl");
    if (!m || !m.dataset.id || !getSelection().isCollapsed) return;
    var id = +m.dataset.id;
    for (var i = 0; i < hls.length; i++) if (hls[i].id === id) return openEditor(hls[i], m);
  });
  D.addEventListener("mousedown", function (e) {
    if (ed.style.display === "flex" && !ed.contains(e.target)) closeEditor();
  });
  D.addEventListener("keydown", function (e) {
    if (e.key === "Escape") { closeEditor(); hide(sel); }
  });
  addEventListener("scroll", function () { hide(sel); if (ed.style.display === "flex") closeEditor(); }, {passive: true});

  // ---- Notebook ----
  var list = nb.querySelector("ol");
  function ordered() {
    function pos(h) {
      var m = h.id && root.querySelector('mark[data-id="' + h.id + '"]');
      return m ? m : null;
    }
    return hls.filter(function (h) { return h.id; }).sort(function (x, y) {
      var a = pos(x), b = pos(y);
      if (a && b) return a.compareDocumentPosition(b) & 4 ? -1 : 1;
      if (a) return -1;
      if (b) return 1;
      return x.id - y.id;
    });
  }
  function renderNotebook() {
    var count = ordered().length;
    $("nb-count").textContent = count ? "Notes (" + count + ")" : "Notes";
    if (nb.style.display !== "flex") return;
    list.textContent = "";
    var items = ordered();
    if (!items.length) {
      list.appendChild(el("div", "empty", "Select text in the article to highlight it. Highlights and notes for this page are listed here."));
      return;
    }
    items.forEach(function (h) {
      var li = el("li", h.colour);
      li.appendChild(el("div", "q", h.quote.length > 240 ? h.quote.slice(0, 240) + "…" : h.quote));
      if (h.note) li.appendChild(el("div", "n", h.note));
      if (!h.found) li.appendChild(el("div", "lost", "Not found in this version of the page"));
      li.addEventListener("click", function () {
        var m = root.querySelector('mark[data-id="' + h.id + '"]');
        if (!m) return;
        m.scrollIntoView({block: "center", behavior: "smooth"});
        m.classList.add("flash");
        setTimeout(function () { m.classList.remove("flash"); }, 1400);
      });
      list.appendChild(li);
    });
  }
  function toggleNotebook() {
    var on = nb.style.display !== "flex";
    nb.style.display = on ? "flex" : "none";
    $("nb-toggle").classList.toggle("on", on);
    renderNotebook();
  }
  $("nb-toggle").addEventListener("click", toggleNotebook);
  $("nb-close").addEventListener("click", toggleNotebook);
  $("nb-copy").addEventListener("click", function () {
    var title = ($("title") || {}).textContent || "";
    post({t: "copy", text: markdown(ordered(), title)});
    var b = $("nb-copy");
    b.textContent = "Copied";
    setTimeout(function () { b.textContent = "Copy as Markdown"; }, 1500);
  });

  // ---- Control bar ----
  bar.addEventListener("click", function (e) {
    var b = e.target.closest("button");
    if (!b) return;
    switch (b.id) {
      case "sz-down": setPref("size", pref.size - 1); break;
      case "sz-up": setPref("size", pref.size + 1); break;
      case "w-cycle": setPref("width", (pref.width + 1) % WIDTHS.length); break;
      case "exit": post({t: "exit"}); break;
      default: if (b.classList.contains("theme")) setPref("theme", +b.dataset.t);
    }
  });
  var idle = 0;
  function wake() {
    bar.classList.remove("away");
    clearTimeout(idle);
    idle = setTimeout(function () { if (!bar.matches(":hover")) bar.classList.add("away"); }, 3200);
  }
  addEventListener("mousemove", wake);
  addEventListener("scroll", wake, {passive: true});
  addEventListener("keydown", wake);

  applyPrefs();
  readHighlights().forEach(function (h) {
    if (typeof h.id !== "number" || typeof h.quote !== "string" || COLOURS.indexOf(h.colour) < 0) return;
    hls.push({id: h.id, ref: 0, quote: h.quote, prefix: String(h.prefix || ""), suffix: String(h.suffix || ""), colour: h.colour, note: String(h.note || ""), found: false});
  });
  hls.forEach(place);
  renderNotebook();
  wake();
})();
