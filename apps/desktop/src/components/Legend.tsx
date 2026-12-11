// One legend for every view. A button in the top bar opens a card that explains the
// colours of the view you are on: tiers, line types, marks, grades, and data lines.

import { Info } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { GRADE_COLOR } from "../lib/integrity";
import { play } from "../lib/sound";
import {
  isStorage,
  KIND_ORDER,
  KIND_TITLE,
  kindColor,
  SUPPORT_BLURB,
  SUPPORT_TITLE,
  type Support,
} from "../lib/storage";
import { BIGO_COLOR, PROTOCOL_COLOR, TIER_BLURB, TIER_COLOR, TIER_ORDER } from "../lib/theme";
import { useStore, type View } from "../store";
import { ErLegend } from "./er/ErView";

type Section = "tiers" | "lines" | "marks" | "grades" | "bigo" | "data" | "kinds";

/** Which colour groups each view uses, in reading order. */
const SECTIONS: Partial<Record<View, Section[]>> = {
  system: ["tiers", "lines", "marks"],
  architecture: ["tiers", "lines", "marks", "grades", "bigo"],
  ui: ["tiers", "marks"],
  er: ["data"],
  packages: ["grades"],
  storage: ["kinds"],
};

const MARKS: { c: string; t: string; d: string }[] = [
  { c: "var(--prop-add)", t: "Proposed", d: "New in a proposal; nothing is written yet" },
  { c: "var(--prop-chg)", t: "Changed", d: "Edited by a proposal" },
  { c: "var(--prop-del)", t: "Removed", d: "A proposal deletes it" },
  { c: "var(--danger)", t: "Weak spot", d: "Red rim: breaks an integrity rule" },
];

const GRADES: [string, string][] = [
  ["A", "Sound"],
  ["B", "Good"],
  ["C", "Fair"],
  ["D", "Weak"],
  ["E", "Poor"],
];

function Swatch({ c }: { c: string }) {
  return <i className="ak-lg-sw" style={{ background: c }} />;
}

function Body({ sections }: { sections: Section[] }) {
  return (
    <>
      {sections.includes("tiers") && (
        <section>
          <h4>Tiers</h4>
          {TIER_ORDER.map((t) => (
            <div key={t} className="ak-lg-row">
              <Swatch c={TIER_COLOR[t]} />
              <b>{t}</b>
              <span>{TIER_BLURB[t]}</span>
            </div>
          ))}
        </section>
      )}
      {sections.includes("lines") && (
        <section>
          <h4>Arrows</h4>
          {Object.entries(PROTOCOL_COLOR).map(([k, c]) => (
            <div key={k} className="ak-lg-row">
              <i className="ak-lg-line" style={{ background: c }} />
              <b>{k}</b>
            </div>
          ))}
        </section>
      )}
      {sections.includes("marks") && (
        <section>
          <h4>Marks</h4>
          {MARKS.map((m) => (
            <div key={m.t} className="ak-lg-row">
              <Swatch c={m.c} />
              <b>{m.t}</b>
              <span>{m.d}</span>
            </div>
          ))}
        </section>
      )}
      {sections.includes("grades") && (
        <section>
          <h4>Health grade</h4>
          <div className="ak-lg-grades">
            {GRADES.map(([g, t]) => (
              <span key={g} title={t}>
                <i className="ak-grade" style={{ "--g": GRADE_COLOR[g] } as React.CSSProperties}>
                  {g}
                </i>
                {t}
              </span>
            ))}
          </div>
        </section>
      )}
      {sections.includes("bigo") && (
        <section>
          <h4>Cost of a function</h4>
          <div className="ak-lg-chips">
            {Object.entries(BIGO_COLOR).map(([k, c]) => (
              <span key={k} style={{ background: c }}>
                {k}
              </span>
            ))}
          </div>
        </section>
      )}
      {sections.includes("kinds") && (
        <section>
          <h4>File kinds</h4>
          {KIND_ORDER.map((k) => (
            <div key={k} className="ak-lg-row">
              <Swatch c={kindColor(k)} />
              <b>{KIND_TITLE[k]}</b>
              <span>{isStorage(k) ? "Storage or asset" : "In the Code map"}</span>
            </div>
          ))}
          <h4>What FolderKnower does with a file</h4>
          {(Object.keys(SUPPORT_TITLE) as Support[]).map((s) => (
            <div key={s} className="ak-lg-row">
              <b>{SUPPORT_TITLE[s]}</b>
              <span>{SUPPORT_BLURB[s]}</span>
            </div>
          ))}
        </section>
      )}
      {sections.includes("data") && (
        <section>
          <h4>Table links</h4>
          <ErLegend />
        </section>
      )}
    </>
  );
}

/** The top-bar button and its card. Hidden on views with no colour code to explain. */
export function LegendButton() {
  const view = useStore((s) => s.view);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const off = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("pointerdown", off);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", off);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  const sections = SECTIONS[view];
  if (!sections) return null;
  return (
    <div className="ak-menu-wrap" ref={ref}>
      <button
        type="button"
        className={`ak-tool ${open ? "on" : ""}`}
        title="Legend: what the colours mean"
        aria-expanded={open}
        onClick={() => {
          play(open ? "close" : "open");
          setOpen((o) => !o);
        }}
      >
        <Info size={15} strokeWidth={2.4} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            className="ak-legend"
            role="dialog"
            aria-label="Legend"
            initial={{ opacity: 0, y: -6, filter: "blur(3px)" }}
            animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
            exit={{ opacity: 0, y: -6, filter: "blur(3px)" }}
            transition={{ duration: 0.22, ease: [0.32, 0.72, 0, 1] }}
          >
            <Body sections={sections} />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
