// Inspect overlay for a live page, injected after source.js. Hover an element: its box, tag,
// size in px and source file:line. Click: hand it to FolderKnower (the click does not reach the
// page). Press I or use the pill to switch between inspecting and using the page normally.
// The page gets no app permissions: a pick is a navigation to folderknower.pick, which the
// app blocks and reads.
(() => {
  if (window.top !== window || window.__fkInspect) return;
  window.__fkInspect = true;
  const { source, label } = window.__fk;
  let on = true;
  let cur = null;
  let tok = 0;
  const esc = (x) =>
    String(x).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

  const css = `
  .fk-box{position:fixed;pointer-events:none;z-index:2147483646;border:1.5px solid oklch(70% 0.15 250);background:oklch(70% 0.15 250 / .12);border-radius:3px;transition:all .06s ease-out}
  .fk-tip{position:fixed;pointer-events:none;z-index:2147483647;font:500 12px/1.35 ui-monospace,SFMono-Regular,Menlo,monospace;color:#f4f4f5;background:oklch(22% 0.01 260 / .94);border:1px solid #ffffff22;padding:6px 8px;border-radius:6px;max-width:420px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .fk-tip b{color:oklch(78% 0.14 350);font-weight:600}.fk-tip i{color:#a1a1aa;font-style:normal}
  .fk-pill{position:fixed;right:12px;bottom:12px;z-index:2147483647;font:600 12px system-ui,sans-serif;padding:7px 12px;border-radius:999px;border:1px solid #ffffff22;background:oklch(22% 0.01 260 / .94);color:#f4f4f5;cursor:pointer}
  .fk-pill[data-on="1"]{background:oklch(55% 0.17 250);border-color:oklch(65% 0.15 250)}`;

  function mount() {
    if (document.querySelector(".fk-pill")) return;
    const st = document.createElement("style");
    st.textContent = css;
    const box = document.createElement("div");
    box.className = "fk-box";
    box.style.display = "none";
    const tip = document.createElement("div");
    tip.className = "fk-tip";
    tip.style.display = "none";
    const pill = document.createElement("button");
    pill.className = "fk-pill";
    const paint = () => {
      pill.dataset.on = on ? "1" : "0";
      pill.textContent = on ? "Inspecting · click to pick · I" : "Using page · I to inspect";
      if (!on) {
        box.style.display = "none";
        tip.style.display = "none";
      }
    };
    pill.addEventListener("click", (e) => {
      e.stopPropagation();
      on = !on;
      paint();
    });
    paint();
    document.documentElement.append(st, box, tip, pill);

    const ours = (t) => t === pill || t === box || t === tip;
    document.addEventListener(
      "mousemove",
      async (e) => {
        if (!on || ours(e.target)) return;
        const el = e.target;
        if (!(el instanceof Element) || el === cur) return;
        cur = el;
        const r = el.getBoundingClientRect();
        Object.assign(box.style, {
          display: "block",
          left: `${r.left}px`,
          top: `${r.top}px`,
          width: `${r.width}px`,
          height: `${r.height}px`,
        });
        const my = ++tok;
        const cls = [...el.classList].slice(0, 2).map((c) => `.${c}`).join("");
        const head = `<b>${el.tagName.toLowerCase()}</b>${esc(cls)} <i>${Math.round(r.width)}×${Math.round(r.height)} px</i>`;
        tip.innerHTML = head;
        tip.style.display = "block";
        const ty = r.top > 40 ? r.top - 34 : r.bottom + 6;
        Object.assign(tip.style, { left: `${Math.max(4, r.left)}px`, top: `${ty}px` });
        const s = await source(el);
        if (my !== tok) return;
        if (s) {
          const f = String(s.file).split("/").slice(-2).join("/");
          tip.innerHTML = `${head} <i>·</i> ${esc(f)}${s.line ? `:${s.line}` : ""}`;
        }
      },
      true,
    );
    const block = (e) => {
      if (!on || ours(e.target)) return;
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
    };
    for (const ev of ["mousedown", "mouseup", "pointerdown", "pointerup", "dblclick"])
      document.addEventListener(ev, block, true);
    document.addEventListener(
      "click",
      async (e) => {
        if (!on || ours(e.target)) return;
        block(e);
        const el = e.target.closest(window.__fk.SEL) || e.target;
        const r = el.getBoundingClientRect();
        const s = await source(el);
        const q = new URLSearchParams({
          tag: el.tagName.toLowerCase(),
          label: label(el) || "",
          file: s?.file || "",
          line: s?.line ? String(s.line) : "",
          w: String(Math.round(r.width)),
          h: String(Math.round(r.height)),
          page: location.pathname,
        });
        location.href = `https://folderknower.pick/?${q}`;
      },
      true,
    );
    document.addEventListener("keydown", (e) => {
      if (e.key.toLowerCase() === "i" && !/INPUT|TEXTAREA/.test(document.activeElement?.tagName || "")) {
        on = !on;
        paint();
      }
    });
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", mount);
  else mount();
})();
