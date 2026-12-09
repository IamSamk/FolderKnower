// Download the diagram on screen (System, Flow or Memory) as PNG or SVG.

import { Check, Download } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { downloadDiagram, type ImageKind } from "../../lib/diagramExport";

const KINDS: { k: ImageKind; label: string; hint: string }[] = [
  { k: "png", label: "PNG image", hint: "For slides, docs and chats" },
  { k: "svg", label: "SVG vector", hint: "Sharp at any size; opens in any browser" },
];

export function DownloadDiagram({
  target,
  name,
}: {
  /** Finds the element to draw at the moment of download. */
  target: () => HTMLElement | null;
  name: string;
}) {
  const [open, setOpen] = useState(false);
  const [state, setState] = useState<"idle" | "busy" | "done" | "error">("idle");
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const off = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("pointerdown", off);
    return () => window.removeEventListener("pointerdown", off);
  }, [open]);
  const run = async (k: ImageKind) => {
    setOpen(false);
    const el = target();
    if (!el) return;
    setState("busy");
    try {
      const saved = await downloadDiagram(el, name, k);
      setState(saved ? "done" : "idle");
    } catch {
      setState("error");
    }
    window.setTimeout(() => setState("idle"), 1800);
  };
  return (
    <div className="ak-menu-wrap" ref={ref}>
      <button
        type="button"
        className="ak-btn"
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={state === "busy"}
        onClick={() => setOpen((o) => !o)}
        title="Download this diagram"
      >
        {state === "done" ? <Check size={14} /> : <Download size={14} />}
        {state === "busy"
          ? "Drawing…"
          : state === "done"
            ? "Saved"
            : state === "error"
              ? "Could not save"
              : "Download"}
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            role="menu"
            className="ak-menu"
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.14 }}
          >
            {KINDS.map((it) => (
              <button key={it.k} type="button" role="menuitem" onClick={() => void run(it.k)}>
                <Download size={15} strokeWidth={2.4} />
                <span>
                  <b>{it.label}</b>
                  <span className="ak-muted">{it.hint}</span>
                </span>
              </button>
            ))}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
