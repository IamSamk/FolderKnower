// Plans inside the Proposals drawer: what the agent says it will do, step by step.
// Each target is a button that jumps to its box on the Code map; new things are dashed.

import { Check, Eye, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { listPlans, nodeOf, type Plan, removePlan, setStepDone } from "../../lib/plans";
import { canPropose } from "../../lib/proposals";
import { useStore } from "../../store";

const KIND = { add: "+ add", change: "~ change", remove: "- remove", check: "? check" } as const;

function PlanCard({ p, onChange }: { p: Plan; onChange: () => void }) {
  const root = useStore((s) => s.root);
  const ix = useStore((s) => s.ix);
  const reveal = useStore((s) => s.reveal);
  const showing = useStore((s) => s.previewPlan?.id === p.id);
  const setPlan = useStore((s) => s.setPreviewPlan);
  const has = (id: string) => Boolean(ix && (ix.fns.has(id) || ix.files.has(id)));
  const done = p.steps.filter((s) => s.done).length;
  return (
    <div className={`ak-tool-card ak-plan ${showing ? "on" : ""}`}>
      <div className="flex items-center gap-1.5">
        <b>{p.title}</b>
        <span className="ak-chip ml-auto">
          {done}/{p.steps.length}
        </span>
        <button
          type="button"
          className={`ak-iconbtn ${showing ? "on" : ""}`}
          aria-pressed={showing}
          title="Mark the plan's boxes on the Code map"
          onClick={() => setPlan(showing ? null : p)}
        >
          <Eye size={15} />
        </button>
        <button
          type="button"
          className="ak-iconbtn"
          aria-label="Delete plan"
          onClick={() => {
            if (showing) setPlan(null);
            if (root) removePlan(root, p.id).finally(onChange);
          }}
        >
          <X size={14} />
        </button>
      </div>
      {p.intent && <p className="ak-muted">{p.intent}</p>}
      {p.steps.map((s, i) => (
        <div key={`${i}-${s.title}`} className={`ak-plan-step ${s.done ? "done" : ""}`}>
          <button
            type="button"
            className="ak-iconbtn"
            aria-pressed={s.done}
            aria-label={s.done ? "Mark not done" : "Mark done"}
            onClick={() => {
              if (!root) return;
              setStepDone(root, p.id, i, !s.done).then((np) => {
                if (showing) setPlan(np);
                onChange();
              }, onChange);
            }}
          >
            {s.done ? <Check size={14} /> : <span className="ak-mono">{i + 1}</span>}
          </button>
          <div>
            <div className="ak-plan-title">
              <span className="ak-muted text-[11px]">{KIND[s.kind]} </span>
              {s.title}
            </div>
            {s.note && <div className="ak-muted text-[12px]">{s.note}</div>}
            <div className="ak-plan-targets">
              {s.targets.map((t) => {
                const id = nodeOf(t, has);
                return id ? (
                  <button
                    key={t}
                    type="button"
                    className="ak-plan-target ak-mono"
                    onClick={() => {
                      setPlan(p);
                      reveal(id);
                    }}
                    title={id}
                  >
                    {t.replace(/^fn:/, "")}
                  </button>
                ) : (
                  <span key={t} className="ak-plan-target new ak-mono" title="Not in the code yet">
                    new: {t.replace(/^fn:/, "")}
                  </span>
                );
              })}
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}

export function usePlans() {
  const root = useStore((s) => s.root);
  const [list, setList] = useState<Plan[]>([]);
  const refresh = useCallback(() => {
    listPlans(root).then(setList, () => setList([]));
  }, [root]);
  useEffect(() => {
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);
  return { list, refresh };
}

export function PlansSection({ list, refresh }: { list: Plan[]; refresh: () => void }) {
  const root = useStore((s) => s.root);
  if (!canPropose(root)) return null;
  return (
    <>
      {list.map((p) => (
        <PlanCard key={p.id} p={p} onChange={refresh} />
      ))}
    </>
  );
}
