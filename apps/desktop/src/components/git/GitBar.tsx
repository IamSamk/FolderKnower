// The slim bar that shows while Git mode is on: which two versions are compared, what
// changed, a legend for the colours, and the way out.

import { GitBranch, Undo2, X } from "lucide-react";
import { LEGEND } from "../../lib/gitmode";
import { diffSummary } from "../../lib/history";
import { useStore } from "../../store";

const short = (sha: string) => sha.slice(0, 7);

export function Legend() {
  return (
    <ul className="ak-gitlegend" aria-label="Colour legend">
      {LEGEND.map((l) => (
        <li
          key={l.status}
          className="ak-gitlegend-item"
          title={l.hint}
          style={
            l.status === "same"
              ? undefined
              : ({
                  "--sw": `var(--prop-${l.status === "added" ? "add" : l.status === "removed" ? "del" : "chg"})`,
                } as React.CSSProperties)
          }
        >
          <span className={`ak-gswatch ${l.status}`} />
          {l.word}
        </li>
      ))}
    </ul>
  );
}

export function GitBar() {
  const compare = useStore((s) => s.compare);
  const back = useStore((s) => s.backToNow);
  const exit = useStore((s) => s.setGitMode);
  const d = compare?.diff;
  const delta = d ? d.integrityAfter - d.integrityBefore : 0;
  return (
    <div className="ak-gitbar" role="status">
      <GitBranch size={15} strokeWidth={2.4} />
      <b>Git mode</b>
      {compare && d ? (
        <>
          <span className="ak-gitbar-pair">
            <span className="ak-mono">{compare.base ? short(compare.base.sha) : "empty"}</span>
            {" → "}
            <span className="ak-mono">{short(compare.head.sha)}</span> {compare.head.subject}
          </span>
          <span className="ak-chip">{diffSummary(d)}</span>
          <span
            className={`ak-chip ${delta < 0 ? "ak-delta-down" : delta > 0 ? "ak-delta-up" : ""}`}
            title="Integrity before and after"
          >
            {d.gradeBefore} {d.integrityBefore} → {d.gradeAfter} {d.integrityAfter}
          </span>
          <button type="button" className="ak-btn" onClick={back}>
            <Undo2 size={13} strokeWidth={2.4} />
            Back to now
          </button>
        </>
      ) : (
        <span className="ak-muted">Pick a commit to see what it changed.</span>
      )}
      <button type="button" className="ak-btn" onClick={() => exit(false)}>
        <X size={13} strokeWidth={2.4} />
        Exit
      </button>
    </div>
  );
}
