// Keeps the window in step with the agent: polls a cheap stamp of `.fknow`, and when the
// agent calls `show` (writes `.fknow/focus.json`) opens the plan, proposal or history it
// asked for. Polling a few directory listings every two seconds costs nothing.

import { useEffect, useRef } from "react";
import { useStore } from "../store";
import { gitLog, graphAt } from "./history";
import { agentState, listPlans } from "./plans";
import { canPropose, listProposals } from "./proposals";

export function useAgentSync(onChange: () => void) {
  const root = useStore((s) => s.root);
  const seen = useRef({ stamp: "", at: 0 });
  const cb = useRef(onChange);
  cb.current = onChange;
  useEffect(() => {
    if (!canPropose(root)) return;
    seen.current = { stamp: "", at: -1 };
    let stop = false;
    const tick = async () => {
      try {
        const st = await agentState(root);
        if (stop) return;
        const first = seen.current.at === -1;
        if (st.stamp !== seen.current.stamp) {
          seen.current.stamp = st.stamp;
          cb.current();
        }
        const f = st.focus;
        if (!f) {
          seen.current.at = Math.max(seen.current.at, 0);
          return;
        }
        // A hint left from before the window opened is not shown again.
        const fresh = !first && f.at !== seen.current.at;
        seen.current.at = f.at;
        if (fresh) await apply(root, f);
      } catch {
        /* not a folder any more, or the file is mid-write: try again next tick */
      }
    };
    void tick();
    const t = setInterval(tick, 2000);
    return () => {
      stop = true;
      clearInterval(t);
    };
  }, [root]);
}

async function apply(root: string, f: import("./plans").Focus) {
  const s = useStore.getState();
  if (f.kind === "plan") {
    const p = (await listPlans(root)).find((x) => x.id === f.id);
    if (!p) return;
    useStore.setState({ view: "architecture", proposalsOpen: true, previewPlan: p });
  } else if (f.kind === "proposal") {
    const p = (await listProposals(root)).find((x) => x.id === f.id);
    if (!p) return;
    useStore.setState({ view: "architecture", proposalsOpen: true, previewProposal: p });
  } else if (f.kind === "history") {
    const log = await gitLog(root);
    const at = log.find((c) => c.sha.startsWith(f.from));
    const now = s.version?.now ?? s.ix;
    if (!at || !now) return;
    const v = await graphAt(root, at.sha, now.g);
    useStore.setState({ view: "system" });
    s.showVersion(at, v.graph, v.diff);
  }
}
