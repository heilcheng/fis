// Reading mode extractor. Runs in fis's own content world and returns a JSON string:
// {title, byline, site, blocks}. A block is {k, t} with t a list of [text, flag] runs
// (k: h2 h3 h4 p quote caption), {k:"pre", x}, {k:"ul"|"ol", items:[runs]} or
// {k:"table", rows:[[runs]]}. Page markup is never passed on, only text and flags.
(function () {
  try {
    var body = document.body;
    if (!body) return null;
    var BAD = /(^|[\s_-])(ad|ads|advert|advertisement|sponsor|sponsored|promo|promoted|share|sharing|social|comment|comments|related|newsletter|cookie|cookies|banner|subscribe|popup|modal|breadcrumb|breadcrumbs|outbrain|taboola|paywall|recirc|toolbar|navbox|hatnote|editsection|reflist|references|reference|infobox|sidebar|noprint|toc|shortdescription|catlinks|ambox|mbox)([\s_-]|$)/i;
    var DROP = {SCRIPT: 1, STYLE: 1, NOSCRIPT: 1, IFRAME: 1, FORM: 1, NAV: 1, ASIDE: 1, FOOTER: 1, HEADER: 1, BUTTON: 1, SELECT: 1, SVG: 1, CANVAS: 1, VIDEO: 1, AUDIO: 1, OBJECT: 1, EMBED: 1, DIALOG: 1, TEMPLATE: 1, INPUT: 1, TEXTAREA: 1, IMG: 1, PICTURE: 1, MAP: 1, LINK: 1, META: 1};
    var INLINE = {A: 1, SPAN: 1, EM: 1, I: 1, STRONG: 1, B: 1, CODE: 1, SMALL: 1, SUB: 1, SUP: 1, MARK: 1, U: 1, ABBR: 1, CITE: 1, Q: 1, TIME: 1, S: 1, DEL: 1, INS: 1, KBD: 1, VAR: 1, BDI: 1, DFN: 1, SAMP: 1, FONT: 1, BR: 1, WBR: 1};
    var MAXBLOCKS = 3000, MAXCHARS = 1500000;
    var chars = 0;

    function textOf(el) { return (el.textContent || "").replace(/\s+/g, " ").trim(); }
    function name(el) { return (el.id || "") + " " + (typeof el.className === "string" ? el.className : ""); }
    function linkDensity(el) {
      var total = textOf(el).length;
      if (!total) return 0;
      var linked = 0, links = el.getElementsByTagName("a");
      for (var i = 0; i < links.length; i++) linked += textOf(links[i]).length;
      return Math.min(1, linked / total);
    }
    function hidden(el) {
      if (el.hidden || el.getAttribute("aria-hidden") === "true") return true;
      var st = el.style;
      if (st && (st.display === "none" || st.visibility === "hidden")) return true;
      try {
        var cs = getComputedStyle(el);
        return cs.display === "none" || cs.visibility === "hidden";
      } catch (e) { return false; }
    }
    var pageLen = textOf(body).length;
    // Wrappers named like an ad are dropped, unless they hold most of the page.
    function skip(el, root) {
      if (el === root) return false;
      if (DROP[el.tagName.toUpperCase()]) return true;
      if (hidden(el)) return true;
      var role = el.getAttribute("role");
      if (role === "navigation" || role === "banner" || role === "contentinfo" || role === "complementary" || role === "search") return true;
      if (BAD.test(name(el)) && textOf(el).length < pageLen * 0.6) return true;
      if (/(^|[\s_-])(byline|author|timestamp|dateline|published|pubdate)([\s_-]|$)/i.test(name(el)) && textOf(el).length < 150) return true;
      return false;
    }

    // Candidate scoring: paragraphs vote for their parent and grandparent.
    var scores = new Map();
    function bump(el, n) { scores.set(el, (scores.get(el) || 0) + n); }
    function initial(el) {
      var t = el.tagName.toUpperCase(), n = 0;
      if (t === "ARTICLE") n += 8;
      else if (t === "MAIN") n += 5;
      else if (t === "SECTION" || t === "DIV") n += 1;
      else if (t === "BODY" || t === "HTML") n -= 5;
      if (el.getAttribute("itemprop") === "articleBody" || el.getAttribute("role") === "main") n += 8;
      if (BAD.test(name(el))) n -= 10;
      if (/(^|[\s_-])(article|post|entry|story|content|body|text|prose)([\s_-]|$)/i.test(name(el))) n += 3;
      return n;
    }
    var paras = body.querySelectorAll("p, pre, td, blockquote");
    for (var i = 0; i < paras.length; i++) {
      var p = paras[i], len = textOf(p).length;
      if (len < 25) continue;
      var parent = p.parentElement;
      if (!parent) continue;
      var bad = false;
      for (var up = p, d = 0; up && d < 6; up = up.parentElement, d++) {
        var tn = up.tagName.toUpperCase();
        if (DROP[tn] && tn !== "BODY" && tn !== "HEADER") { bad = true; break; }
      }
      if (bad) continue;
      if (!scores.has(parent)) scores.set(parent, initial(parent));
      var grand = parent.parentElement;
      if (grand && !scores.has(grand)) scores.set(grand, initial(grand));
      var vote = 1 + (textOf(p).split(",").length - 1) + Math.min(Math.floor(len / 100), 3);
      bump(parent, vote);
      if (grand) bump(grand, vote / 2);
    }
    var best = null, bestScore = 0;
    scores.forEach(function (score, el) {
      var s = score * (1 - linkDensity(el));
      if (s > bestScore) { bestScore = s; best = el; }
    });
    // A winner that is only one section of a longer article gives way to its parent,
    // as long as the parent is still mostly paragraphs and not link clutter. Long articles
    // split into sections need several steps up.
    function prose(el) {
      var n = 0, ps = el.querySelectorAll("p, li, blockquote");
      for (var i = 0; i < ps.length; i++) {
        var len = textOf(ps[i]).length;
        if (len >= 25) n += len;
      }
      return n;
    }
    for (var climb = 0; best && climb < 5; climb++) {
      var par = best.parentElement;
      if (!par || par === body || par === document.documentElement) break;
      var mine = prose(best), theirs = prose(par), all = textOf(par).length || 1;
      if (theirs < mine * 1.15 || theirs / all < 0.45 || linkDensity(par) > 0.4 || BAD.test(name(par))) break;
      best = par;
    }

    var out;
    function run(root) {
      var blocks = [];
      chars = 0;
      walk(root, root, blocks);
      return blocks;
    }
    function total(blocks) {
      var n = 0;
      blocks.forEach(function (b) {
        if (b.t) b.t.forEach(function (r) { n += r[0].length; });
        else if (b.x) n += b.x.length;
        else if (b.items) b.items.forEach(function (it) { it.forEach(function (r) { n += r[0].length; }); });
        else if (b.rows) b.rows.forEach(function (row) { row.forEach(function (c) { c.forEach(function (r) { n += r[0].length; }); }); });
      });
      return n;
    }

    // Inline content to runs: text with a flag for emphasis ("i"), strong ("b") or code ("c").
    function inline(node, flag, runs) {
      for (var c = node.firstChild; c; c = c.nextSibling) {
        if (c.nodeType === 3) {
          var text = c.nodeValue.replace(/\s+/g, " ");
          if (text) runs.push([text, flag]);
        } else if (c.nodeType === 1) {
          var tag = c.tagName.toUpperCase();
          if (tag === "BR") { runs.push(["\n", ""]); continue; }
          if (DROP[tag] || hidden(c)) continue;
          if (tag === "SUP" && /^\[?\d+\]?$/.test(textOf(c))) continue;
          var f = flag;
          if (tag === "EM" || tag === "I" || tag === "CITE") f = "i";
          else if (tag === "STRONG" || tag === "B") f = "b";
          else if (tag === "CODE" || tag === "KBD" || tag === "SAMP") f = "c";
          var block = !INLINE[tag];
          if (block) runs.push(["\n", ""]);
          inline(c, f, runs);
          if (block) runs.push(["\n", ""]);
        }
      }
      return runs;
    }
    // Merge neighbours with the same flag and trim the ends.
    function tidy(runs) {
      var merged = [];
      runs.forEach(function (r) {
        var last = merged[merged.length - 1];
        if (last && last[1] === r[1]) last[0] += r[0]; else merged.push([r[0], r[1]]);
      });
      merged.forEach(function (r) { r[0] = r[0].replace(/ *\n */g, "\n").replace(/\n{3,}/g, "\n\n"); });
      while (merged.length && !merged[0][0].replace(/^[\s]+/, "")) merged.shift();
      if (merged.length) merged[0][0] = merged[0][0].replace(/^\s+/, "");
      while (merged.length && !merged[merged.length - 1][0].replace(/\s+$/, "")) merged.pop();
      if (merged.length) merged[merged.length - 1][0] = merged[merged.length - 1][0].replace(/\s+$/, "");
      return merged;
    }
    function plain(runs) { return runs.map(function (r) { return r[0]; }).join(""); }
    function push(blocks, b) {
      if (blocks.length >= MAXBLOCKS || chars > MAXCHARS) return;
      blocks.push(b);
    }
    function emit(blocks, kind, runs) {
      runs = tidy(runs);
      var text = plain(runs);
      if (!text.trim()) return;
      chars += text.length;
      push(blocks, {k: kind, t: runs});
    }

    function walk(el, root, blocks) {
      var pending = [];
      function flush() {
        if (!pending.length) return;
        // Older pages separate paragraphs with two line breaks instead of <p>.
        var part = [], joined = [];
        pending.forEach(function (r) {
          var last = joined[joined.length - 1];
          if (last && last[1] === r[1]) last[0] += r[0]; else joined.push([r[0], r[1]]);
        });
        joined.forEach(function (r) {
          var pieces = r[0].split(/\n\s*\n/);
          pieces.forEach(function (piece, i) {
            if (i > 0) { emit(blocks, "p", part); part = []; }
            if (piece) part.push([piece, r[1]]);
          });
        });
        emit(blocks, "p", part);
        pending = [];
      }
      for (var c = el.firstChild; c; c = c.nextSibling) {
        if (blocks.length >= MAXBLOCKS || chars > MAXCHARS) break;
        if (c.nodeType === 3) {
          var t = c.nodeValue.replace(/\s+/g, " ");
          if (t.trim() || pending.length) pending.push([t, ""]);
          continue;
        }
        if (c.nodeType !== 1) continue;
        var tag = c.tagName.toUpperCase();
        if (skip(c, root)) continue;
        if (INLINE[tag]) {
          if (tag === "BR") { pending.push(["\n", ""]); continue; }
          var runs = [];
          var f = tag === "EM" || tag === "I" ? "i" : tag === "STRONG" || tag === "B" ? "b" : tag === "CODE" ? "c" : "";
          inline(c, f, runs);
          // A link that is a whole line by itself, such as "Read more", is navigation.
          pending = pending.concat(runs);
          continue;
        }
        flush();
        if (/^H[1-6]$/.test(tag)) {
          var h = tidy(inline(c, "", []));
          var text = plain(h).trim();
          if (!text || text.length > 200 || linkDensity(c) > 0.6) continue;
          if (tag === "H1" && titleMatches(text)) continue;
          chars += text.length;
          push(blocks, {k: tag === "H1" || tag === "H2" ? "h2" : tag === "H3" ? "h3" : "h4", t: h});
        } else if (tag === "P") {
          var pr = tidy(inline(c, "", []));
          var ptext = plain(pr);
          if (!ptext.trim()) continue;
          if (linkDensity(c) > 0.9 && ptext.length < 80) continue;
          chars += ptext.length;
          push(blocks, {k: "p", t: pr});
        } else if (tag === "UL" || tag === "OL") {
          if (linkDensity(c) > 0.6) continue;
          var items = [];
          for (var li = c.firstElementChild; li; li = li.nextElementSibling) {
            if (li.tagName.toUpperCase() !== "LI" || hidden(li)) continue;
            var ir = tidy(inline(li, "", []));
            if (plain(ir).trim()) items.push(ir);
            if (items.length >= 200) break;
          }
          if (items.length) {
            items.forEach(function (it) { chars += plain(it).length; });
            push(blocks, {k: tag === "UL" ? "ul" : "ol", items: items});
          }
        } else if (tag === "BLOCKQUOTE") {
          emit(blocks, "quote", inline(c, "", []));
        } else if (tag === "PRE") {
          var code = (c.textContent || "").replace(/\s+$/, "").slice(0, 20000);
          if (code.trim()) { chars += code.length; push(blocks, {k: "pre", x: code}); }
        } else if (tag === "FIGCAPTION") {
          emit(blocks, "caption", inline(c, "", []));
        } else if (tag === "TABLE") {
          if (c.querySelector("table")) { walk(c, root, blocks); continue; }
          var rows = [];
          var trs = c.querySelectorAll("tr");
          for (var r = 0; r < trs.length && rows.length < 80; r++) {
            var cells = [];
            for (var cell = trs[r].firstElementChild; cell; cell = cell.nextElementSibling) {
              if (/^(TD|TH)$/i.test(cell.tagName)) cells.push(tidy(inline(cell, "", [])).slice(0, 30));
            }
            if (cells.length) rows.push(cells.slice(0, 12));
          }
          var ncells = 0;
          rows.forEach(function (row) { ncells += row.length; });
          if (rows.length >= 2 && ncells >= 4 && linkDensity(c) < 0.5) {
            chars += textOf(c).length;
            push(blocks, {k: "table", rows: rows});
          } else if (textOf(c).length > 300) {
            // A table with a cell or two and a lot of text is page layout, as on older
            // sites. Read what is inside it.
            walk(c, root, blocks);
          }
        } else {
          walk(c, root, blocks);
        }
      }
      flush();
    }

    function meta(sel) {
      var m = document.querySelector(sel);
      return m ? (m.getAttribute("content") || "").trim() : "";
    }
    var h1 = document.querySelector("h1");
    var title = meta('meta[property="og:title"]') || (h1 ? textOf(h1) : "") || document.title || "";
    title = title.slice(0, 300);
    function titleMatches(t) {
      var a = t.toLowerCase().replace(/\W+/g, ""), b = title.toLowerCase().replace(/\W+/g, "");
      return a.length > 0 && (b.indexOf(a) === 0 || a.indexOf(b) === 0 || b.indexOf(a) >= 0);
    }
    out = best ? run(best) : [];
    if (total(out) < 600) {
      var wide = document.querySelector("article") || document.querySelector("main,[role=main]");
      if (wide) { var alt = run(wide); if (total(alt) > total(out)) out = alt; }
    }
    if (total(out) < 600) {
      var all = run(body);
      if (total(all) > total(out)) out = all;
    }
    // A first heading that repeats the title is dropped, since the title is shown above.
    if (out.length && out[0].k === "h2" && titleMatches(plain(out[0].t).trim())) out.shift();
    var byline = meta('meta[name="author"]') || meta('meta[property="article:author"]');
    if (!byline) {
      var by = document.querySelector('[rel="author"], [itemprop="author"], .byline, .author, [class*="byline"]');
      if (by) byline = textOf(by);
    }
    if (byline.length > 120 || /^https?:/i.test(byline)) byline = "";
    var site = meta('meta[property="og:site_name"]') || location.hostname.replace(/^www\./, "");
    return JSON.stringify({title: title, byline: byline, site: site.slice(0, 100), blocks: out});
  } catch (e) {
    return null;
  }
})()
