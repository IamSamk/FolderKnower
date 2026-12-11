// Turn a diagram on screen into a PNG or SVG file. The node is drawn at its natural size,
// without the pan and zoom the viewer has applied, on the page background colour.

import { toBlob, toSvg } from "html-to-image";
import { saveBytes } from "./backend";

export type ImageKind = "png" | "svg";

function slug(s: string): string {
  return (
    s
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-|-$/g, "") || "diagram"
  );
}

const SVG_PROPS = [
  "fill",
  "stroke",
  "stroke-width",
  "stroke-dasharray",
  "opacity",
  "color",
  "font-family",
  "font-size",
  "font-weight",
] as const;

// html-to-image can drop stylesheet-driven SVG paint, leaving paths filled black. Pin the
// computed paint onto each SVG element as attributes for the capture, then put things back.
function pinSvgPaint(root: HTMLElement): () => void {
  const undo: Array<() => void> = [];
  root
    .querySelectorAll<SVGElement>("svg path, svg text, svg line, svg rect, svg circle")
    .forEach((el) => {
      const cs = getComputedStyle(el);
      for (const p of SVG_PROPS) {
        const prev = el.getAttribute(p);
        el.setAttribute(p, cs.getPropertyValue(p));
        undo.push(() => (prev === null ? el.removeAttribute(p) : el.setAttribute(p, prev)));
      }
    });
  return () => {
    for (const f of undo) f();
  };
}

export async function downloadDiagram(
  node: HTMLElement,
  name: string,
  kind: ImageKind,
): Promise<string | null> {
  const width = node.scrollWidth;
  const height = node.scrollHeight;
  const opts = {
    width,
    height,
    backgroundColor: getComputedStyle(document.documentElement).getPropertyValue("--paper").trim(),
    style: { transform: "none", translate: "none", scale: "none" },
    pixelRatio: 2,
    cacheBust: true,
  };
  const file = `${slug(name)}.${kind}`;
  const restore = pinSvgPaint(node);
  try {
    return await render(node, opts, file, kind);
  } finally {
    restore();
  }
}

async function render(
  node: HTMLElement,
  opts: Parameters<typeof toBlob>[1],
  file: string,
  kind: ImageKind,
): Promise<string | null> {
  if (kind === "svg") {
    const url = await toSvg(node, opts);
    const svg = decodeURIComponent(url.slice(url.indexOf(",") + 1));
    return saveBytes(file, new Blob([svg], { type: "image/svg+xml" }));
  }
  const blob = await toBlob(node, opts);
  return blob ? saveBytes(file, blob) : null;
}
