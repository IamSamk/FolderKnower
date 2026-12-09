// Git history in Diagrams: a timeline of commits under the diagrams. Picking one
// analyses that version (from Git, without touching the working tree) and shows it in
// place of the open map, so every tab and download shows that version. A banner says
// which version is shown and what changed since; "Back to now" returns.

import { History, Undo2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { type Commit, canTravel, diffSummary, gitLog, graphAt } from "../../lib/history";
import { useStore } from "../../store";

const short = (sha: string) => sha.slice(0, 7);
const day = (iso: string) => iso.slice(0, 10);

/** Shown on every tab while an earlier version is open. */
export function VersionBanner({ inStrip = false }: { inStrip?: boolean }) {
  const version = useStore((s) => s.version);
  const back = useStore((s) => s.backToNow);
  const view = useStore((s) => s.view);
  // On Diagrams the history strip carries the banner.
  if (!version || (view === "system" && !inStrip)) return null;
  const { commit, diff } = version;
  const delta = diff.integrityAfter - diff.integrityBefore;
  return (
    <div className={inStrip ? "ak-version-inline" : "ak-version"} role="status">
      <History size={15} strokeWidth={2.4} />
      <span>
        Viewing <b className="ak-mono">{short(commit.sha)}</b> {commit.subject}
        <span className="ak-muted"> · {day(commit.date)}</span>
      </span>
      <span className="ak-muted">Since then: {diffSummary(diff)}</span>
      <span
        className={`ak-chip ${delta < 0 ? "ak-delta-down" : delta > 0 ? "ak-delta-up" : ""}`}
        title="Integrity then and now"
      >
        {diff.gradeBefore} {diff.integrityBefore} → {diff.gradeAfter} {diff.integrityAfter}
      </span>
      <button type="button" className="ak-btn ml-auto shrink-0" onClick={back}>
        <Undo2 size={14} strokeWidth={2.4} />
        Back to now
      </button>
    </div>
  );
}

/** The commit timeline under the Diagrams tab. */
export function HistoryStrip() {
  const root = useStore((s) => s.root);
  const version = useStore((s) => s.version);
  const show = useStore((s) => s.showVersion);
  const back = useStore((s) => s.backToNow);
  const [open, setOpen] = useState(false);
  const [commits, setCommits] = useState<Commit[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [hover, setHover] = useState<Commit | null>(null);

  useEffect(() => {
    if (!open || commits) return;
    gitLog(root).then(
      (l) => setCommits([...l].reverse()),
      (e) => {
        setCommits([]);
        setErr(String(e));
      },
    );
  }, [open, commits, root]);

  if (!canTravel(root)) return null;

  const pick = async (c: Commit) => {
    const now = useStore.getState().version?.now ?? useStore.getState().ix;
    if (!root || !now || busy) return;
    setBusy(c.sha);
    setErr(null);
    try {
      const v = await graphAt(root, c.sha, now.g);
      show(c, v.graph, v.diff);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(null);
    }
  };

  const label = hover ?? version?.commit ?? null;
  return (
    <div className="ak-history">
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            className="ak-history-strip"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 8 }}
          >
            {version && !hover && !err && <VersionBanner inStrip />}
            <div className="ak-history-label" hidden={Boolean(version && !hover && !err)}>
              {err ? (
                <span className="ak-ask-err">{err}</span>
              ) : label ? (
                <>
                  <span className="ak-mono">{short(label.sha)}</span> {label.subject}
                  <span className="ak-muted">
                    {" "}
                    · {day(label.date)} · {label.author}
                  </span>
                </>
              ) : commits === null ? (
                <span className="ak-muted">Reading Git history…</span>
              ) : commits.length === 0 ? (
                <span className="ak-muted">No commits here.</span>
              ) : (
                <span className="ak-muted">
                  {commits.length} commits. Pick one to see the app as it was.
                </span>
              )}
            </div>
            <div className="ak-history-dots">
              {commits?.map((c) => (
                <button
                  key={c.sha}
                  type="button"
                  aria-label={`${short(c.sha)} ${c.subject}`}
                  className={`ak-history-dot ${version?.commit.sha === c.sha ? "on" : ""} ${
                    busy === c.sha ? "busy" : ""
                  }`}
                  onMouseEnter={() => setHover(c)}
                  onMouseLeave={() => setHover(null)}
                  onFocus={() => setHover(c)}
                  onBlur={() => setHover(null)}
                  onClick={() => void pick(c)}
                />
              ))}
              {commits && commits.length > 0 && (
                <button
                  type="button"
                  className={`ak-history-now ${version ? "" : "on"}`}
                  onClick={back}
                >
                  Now
                </button>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
      <button
        type="button"
        className={`ak-tool ak-tool-label ${open ? "on" : ""}`}
        aria-pressed={open}
        onClick={() => setOpen((o) => !o)}
        title="Git history: see the app's architecture at any earlier commit"
      >
        <History size={15} strokeWidth={2.4} />
        History
      </button>
    </div>
  );
}
