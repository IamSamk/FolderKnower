// Shared by the capture probe and the inspect overlay. Resolves a DOM element to the source
// file and line it came from, when the dev build exposes it: React <=18 `_debugSource`,
// React 19 `_debugStack` (resolved through the dev server's source map), Vue `__file`,
// Svelte `__svelte_meta`. Defines `window.__fk = { SEL, source, label }`.
window.__fk ??= (() => {
  const SEL = [
    "button",
    "a[href]",
    "input:not([type=hidden])",
    "textarea",
    "select",
    "summary",
    "[role=button]",
    "[role=link]",
    "[role=tab]",
    "[role=menuitem]",
    "[role=textbox]",
    "[role=searchbox]",
    "[role=combobox]",
    "[role=checkbox]",
    "[role=switch]",
    "[role=slider]",
    "[contenteditable=true]",
  ].join(",");
  const B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const maps = new Map();

  function vlq(str) {
    const out = [];
    let v = 0;
    let shift = 0;
    for (const ch of str) {
      const d = B64.indexOf(ch);
      if (d < 0) continue;
      v += (d & 31) << shift;
      if (d & 32) {
        shift += 5;
      } else {
        out.push(v & 1 ? -(v >>> 1) : v >>> 1);
        v = 0;
        shift = 0;
      }
    }
    return out;
  }

  function decodeMap(json) {
    // Per generated line: [genCol, src, origLine, origCol].
    const lines = [];
    let src = 0;
    let ol = 0;
    let oc = 0;
    for (const line of (json.mappings || "").split(";")) {
      let gc = 0;
      const segs = [];
      for (const seg of line.split(",")) {
        if (!seg) continue;
        const f = vlq(seg);
        gc += f[0];
        if (f.length >= 4) {
          src += f[1];
          ol += f[2];
          oc += f[3];
          segs.push([gc, src, ol, oc]);
        }
      }
      lines.push(segs);
    }
    return { lines, sources: json.sources || [], root: json.sourceRoot || "" };
  }

  function sourceMap(url) {
    if (maps.has(url)) return maps.get(url);
    const p = (async () => {
      try {
        const code = await (await fetch(url)).text();
        const m = code.match(/\/\/[#@] sourceMappingURL=(\S+)\s*$/m);
        if (!m) return null;
        let json;
        if (m[1].startsWith("data:")) {
          const b = m[1].slice(m[1].indexOf(",") + 1);
          json = JSON.parse(
            m[1].includes(";base64")
              ? new TextDecoder().decode(Uint8Array.from(atob(b), (c) => c.charCodeAt(0)))
              : decodeURIComponent(b),
          );
        } else {
          json = await (await fetch(new URL(m[1], url))).json();
        }
        return decodeMap(json);
      } catch {
        return null;
      }
    })();
    maps.set(url, p);
    return p;
  }

  async function original(url, line, col) {
    const sm = await sourceMap(url);
    const path = new URL(url).pathname;
    if (!sm) return { file: path, line };
    const segs = sm.lines[line - 1] || [];
    let best = null;
    for (const s of segs) {
      if (s[0] <= col - 1) best = s;
      else break;
    }
    best = best || segs[0];
    if (!best) return { file: path, line };
    const src = sm.sources[best[1]];
    // Sources are often relative to the module ("App.jsx"); resolve against its URL.
    let file = path;
    if (src) {
      try {
        file = /^\/|^[A-Za-z]:[\\/]/.test(src) ? src : new URL(sm.root + src, url).pathname;
      } catch {
        file = src;
      }
    }
    return { file, line: best[2] + 1 };
  }

  const FRAME = /\(?((?:https?|file):\/\/[^\s)]+?):(\d+):(\d+)\)?\s*$/;
  const VENDOR =
    /node_modules|\/\.vite\/deps\/|react-dom|jsx-dev-runtime|jsx-runtime|\/_next\/static\/chunks\/(?:node_modules|framework)/;
  async function fromStack(stack) {
    for (const l of String(stack).split("\n")) {
      const m = l.match(FRAME);
      if (!m) continue;
      const url = m[1];
      if (VENDOR.test(url) || !url.startsWith(location.origin)) continue;
      return original(url, Number(m[2]), Number(m[3]));
    }
    return null;
  }

  function fiberOf(el) {
    for (const k of Object.keys(el)) if (k.startsWith("__reactFiber$")) return el[k];
    return null;
  }

  async function source(el) {
    const f = fiberOf(el);
    if (f) {
      if (f._debugSource?.fileName)
        return { file: f._debugSource.fileName, line: f._debugSource.lineNumber, via: "react" };
      if (f._debugStack) {
        const s = await fromStack(f._debugStack.stack ?? f._debugStack);
        if (s) return { ...s, via: "react" };
      }
    }
    for (let n = el; n; n = n.parentElement) {
      if (n.__svelte_meta?.loc) {
        const l = n.__svelte_meta.loc;
        return { file: l.file, line: l.line, via: "svelte" };
      }
      const v = n.__vueParentComponent;
      if (v?.type?.__file) return { file: v.type.__file, line: null, via: "vue" };
    }
    return null;
  }

  function label(el) {
    const t =
      el.getAttribute("aria-label") ||
      el.getAttribute("placeholder") ||
      (el.tagName === "INPUT" && ["submit", "button"].includes(el.type) ? el.value : "") ||
      (el.innerText || "").trim() ||
      el.getAttribute("title") ||
      el.getAttribute("name") ||
      el.getAttribute("alt") ||
      el.id ||
      "";
    return t.replace(/\s+/g, " ").slice(0, 80) || null;
  }

  return { SEL, source, label };
})();
