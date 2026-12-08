// Runs inside the rendered page after source.js. Lists every visible interactive element
// with its box (in document pixels) and its source location. Returns plain JSON.
(async () => {
  const { SEL, source, label } = window.__fk;
  const out = [];
  for (const el of document.querySelectorAll(SEL)) {
    if (out.length >= 250) break;
    // An interactive element inside another one is part of it (an icon link in a button).
    if (el.parentElement?.closest(SEL)) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 4 || r.height < 4) continue;
    const cs = getComputedStyle(el);
    if (cs.visibility === "hidden" || cs.display === "none" || Number(cs.opacity) === 0) continue;
    out.push({
      tag: el.tagName.toLowerCase(),
      type: el.getAttribute("type"),
      role: el.getAttribute("role"),
      label: label(el),
      x: r.left + scrollX,
      y: r.top + scrollY,
      w: r.width,
      h: r.height,
      src: await source(el),
    });
  }
  return {
    title: document.title,
    width: document.documentElement.scrollWidth,
    height: document.documentElement.scrollHeight,
    hits: out,
  };
})();
