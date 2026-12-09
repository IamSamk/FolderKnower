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
  if (kind === "svg") {
    const url = await toSvg(node, opts);
    const svg = decodeURIComponent(url.slice(url.indexOf(",") + 1));
    return saveBytes(file, new Blob([svg], { type: "image/svg+xml" }));
  }
  const blob = await toBlob(node, opts);
  return blob ? saveBytes(file, blob) : null;
}
