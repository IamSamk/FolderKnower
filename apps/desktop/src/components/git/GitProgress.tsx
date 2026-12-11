// A calm progress bar for Git work (reading a version, rating a commit). It shows a
// percentage when the work reports one, slides along when it does not, and has Cancel.

import { X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useStore } from "../../store";
import "./git.css";

export function GitProgress() {
  const busy = useStore((s) => s.gitBusy);
  return (
    <AnimatePresence initial={false}>
      {busy && (
        <motion.div
          className="ak-gitprog"
          role="progressbar"
          aria-label={busy.label}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={busy.pct ?? undefined}
          initial={{ opacity: 0, height: 0 }}
          animate={{ opacity: 1, height: "auto" }}
          exit={{ opacity: 0, height: 0 }}
          transition={{ duration: 0.24, ease: [0.32, 0.72, 0, 1] }}
        >
          <div className="ak-gitprog-row">
            <span className="truncate">{busy.label}</span>
            <span className="ak-mono">{busy.pct === null ? "" : `${busy.pct}%`}</span>
            {busy.cancel && (
              <button type="button" className="ak-btn" onClick={busy.cancel}>
                <X size={12} strokeWidth={2.6} />
                Cancel
              </button>
            )}
          </div>
          <div className="ak-gitprog-track">
            <div
              className={`ak-gitprog-fill ${busy.pct === null ? "slide" : ""}`}
              style={busy.pct === null ? undefined : { width: `${busy.pct}%` }}
            />
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
