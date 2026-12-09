// Expectations in the Integrity drawer: each sentence from `.fknow/expectations.json`
// with pass or fail and why. Clicking one draws its path on the Code map: green boxes
// prove it, red boxes break it.

import { useEffect, useState } from "react";
import { checkExpectations, type Outcome } from "../../lib/expectations";
import { canPropose } from "../../lib/proposals";
import { useStore } from "../../store";

export function ExpectationsCard({ onOpen }: { onOpen: (id: string) => void }) {
  const root = useStore((s) => s.root);
  const ix = useStore((s) => s.ix);
  const focus = useStore((s) => s.expectFocus);
  const setFocus = useStore((s) => s.setExpectFocus);
  const [list, setList] = useState<Outcome[] | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!ix) return;
    checkExpectations(root, ix.g).then(
      (l) => {
        setList(l);
        setErr(null);
      },
      (e) => setErr(String(e)),
    );
  }, [root, ix]);

  if (!canPropose(root)) return null;
  const passed = list?.filter((o) => o.passed).length ?? 0;
  return (
    <div className="ak-tool-card">
      <b>Expectations{list?.length ? ` ${passed}/${list.length}` : ""}</b>
      {err && <p className="ak-ask-err">{err}</p>}
      {list?.length === 0 && (
        <p className="ak-muted">
          Write sentences the code must keep true in{" "}
          <code className="ak-tick">.fknow/expectations.json</code>, e.g.{" "}
          <code className="ak-tick">{`{"text": "UI never imports the database", "kind": "neverImports", "from": "src/ui/", "to": "src/db/"}`}</code>
          . Kinds: reaches, neverImports, maxComplexity. Checked on every scan and every proposal.
        </p>
      )}
      {list?.map((o) => (
        <button
          key={o.text}
          type="button"
          className={`ak-tool-row ak-expect-row ${focus?.text === o.text ? "on" : ""}`}
          onClick={() => {
            const on = focus?.text === o.text;
            setFocus(on ? null : o);
            if (!on && o.path[0]) onOpen(o.path[0]);
          }}
        >
          <span className={`ak-expect-dot ${o.passed ? "pass" : "fail"}`} />
          <span>
            {o.text}
            <span className="ak-muted block text-[12px]">{o.reason}</span>
          </span>
        </button>
      ))}
    </div>
  );
}
