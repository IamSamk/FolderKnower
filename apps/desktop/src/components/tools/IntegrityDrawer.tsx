// Integrity drawer: the 0-100 score, its five rules as bars, the worst offenders per
// rule and the files that cost the most. Every row opens its box in Code map.

import { Gauge, X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { GRADE_COLOR } from "../../lib/integrity";
import { useStore } from "../../store";
import { ExpectationsCard } from "./ExpectationsCard";
import { Ticks } from "./HealthDrawer";

export function IntegrityDrawer() {
  const open = useStore((s) => s.integrityOpen);
  const toggle = useStore((s) => s.toggleIntegrity);
  const r = useStore((s) => s.ix?.g.integrity);
  const reveal = useStore((s) => s.reveal);
  const [dim, setDim] = useState<string | null>(null);
  // Opening a box closes the drawer so the box is not hidden behind it.
  const open_ = (id: string) => {
    toggle();
    reveal(id);
  };
  useEffect(() => {
    if (!open) return;
    const k = (e: KeyboardEvent) => e.key === "Escape" && toggle();
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [open, toggle]);
  const active =
    r?.dimensions.find((d) => d.id === dim) ?? r?.dimensions.find((d) => d.score < 100);
  return (
    <AnimatePresence>
      {open && r && (
        <motion.aside
          className="ak-tools"
          initial={{ opacity: 0, x: 40 }}
          animate={{ opacity: 1, x: 0 }}
          exit={{ opacity: 0, x: 40 }}
          transition={{ type: "spring", stiffness: 360, damping: 34 }}
        >
          <div className="ak-tools-top">
            <span
              className="ak-grade ak-grade-lg"
              style={{ "--g": GRADE_COLOR[r.grade] } as React.CSSProperties}
            >
              {r.grade}
            </span>
            <div>
              <div className="text-[15px] font-bold">Integrity {r.score}/100</div>
              <div className="ak-muted text-[12px]">
                {r.files.toLocaleString()} files, {r.functions.toLocaleString()} functions, measured
                without running anything. Same code, same score.
              </div>
            </div>
            <button
              type="button"
              className="ak-iconbtn ml-auto"
              onClick={toggle}
              aria-label="Close"
            >
              <X size={15} />
            </button>
          </div>
          <div className="ak-tools-body">
            <div className="ak-tool-card">
              {r.dimensions.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  className={`ak-integ-bar ${active?.id === d.id ? "on" : ""}`}
                  onClick={() => setDim(d.id)}
                  title={d.rule}
                >
                  <span className="ak-integ-label">{d.label}</span>
                  <span className="ak-integ-track">
                    <motion.span
                      className="ak-integ-fill"
                      initial={{ width: 0 }}
                      animate={{ width: `${d.score}%` }}
                      transition={{ type: "spring", stiffness: 120, damping: 20 }}
                    />
                  </span>
                  <span className="ak-mono text-[12px]">{d.score}</span>
                  <span className="ak-muted text-[11px]">x{d.weight}</span>
                </button>
              ))}
            </div>
            {active && (
              <div className="ak-tool-card">
                <div className="flex items-center gap-1.5">
                  <Gauge size={14} />
                  <b>{active.label}</b>
                  <span className="ak-count ml-auto">
                    {active.passed}/{active.total} pass
                  </span>
                </div>
                <p className="ak-muted">{active.rule}</p>
                {active.offenders.length === 0 && <p>Nothing fails this rule.</p>}
                {active.offenders.map((o) => (
                  <button
                    key={o.nodeId}
                    type="button"
                    className="ak-health-row"
                    onClick={() => open_(o.nodeId)}
                    title="Open in Code map"
                  >
                    <span className="ak-mono ak-muted text-[11.5px]">{o.proof}</span>
                    <span>
                      <Ticks text={o.measured} />
                    </span>
                    <span className="ak-muted text-[12px]">
                      <Ticks text={o.fix} />
                    </span>
                  </button>
                ))}
              </div>
            )}
            {r.hotspots.length > 0 && (
              <div className="ak-tool-card">
                <b>Start here</b>
                <p className="ak-muted">The files that cost the most points.</p>
                {r.hotspots.map((h) => (
                  <button
                    key={h.fileId}
                    type="button"
                    className="ak-tool-row"
                    onClick={() => open_(h.fileId)}
                  >
                    <span className="ak-mono">{h.path}</span>
                    <span className="ak-chip">-{h.cost.toFixed(2)}</span>
                  </button>
                ))}
              </div>
            )}
            <ExpectationsCard onOpen={open_} />
          </div>
        </motion.aside>
      )}
    </AnimatePresence>
  );
}
