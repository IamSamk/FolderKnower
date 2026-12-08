// The parts of Concepts > Data structures that go past the code itself (was the DSA tools
// drawer): structures hidden inside the tools the project uses, everyday problems mapped
// to structures and to functions here, and complexity hot spots. Every row opens the
// function in Code map.

import { ArrowRight } from "lucide-react";
import { useMemo, useState } from "react";
import { candidatesFor, hiddenStructures, hotSpots, PROBLEMS } from "../../lib/dsaTools";
import { DSA_LABEL } from "../../lib/insights";
import { useStore } from "../../store";

function Row({
  id,
  name,
  where,
  chip,
  yes,
}: {
  id: string;
  name?: string;
  where: string;
  chip?: string;
  yes?: boolean;
}) {
  const reveal = useStore((s) => s.reveal);
  return (
    <button
      type="button"
      className="ak-tool-row"
      onClick={() => reveal(id)}
      title="Open in Code map"
    >
      {name && <span className="ak-mono">{name}()</span>}
      <span className="ak-muted ak-mono truncate">{where}</span>
      {chip && <span className={`ak-chip ${yes ? "ak-chip-yes" : ""}`}>{chip}</span>}
      <ArrowRight size={12} className={chip ? "shrink-0" : "ml-auto shrink-0"} />
    </button>
  );
}

export function HiddenStructures() {
  const ix = useStore((s) => s.ix);
  const hidden = useMemo(() => (ix ? hiddenStructures(ix) : []), [ix]);
  if (!hidden.length)
    return <p className="ak-muted">No vector store, agent graph, cache or routes found.</p>;
  return (
    <div className="ak-grid">
      {hidden.map((h) => (
        <div key={h.key} className="ak-tool-card">
          <div className="flex items-baseline gap-2">
            <b>{h.title}</b>
            <span className="ak-chip ml-auto">{DSA_LABEL[h.kind]}</span>
          </div>
          <p>{h.why}</p>
          <Row id={h.ref} where={h.where} />
        </div>
      ))}
    </div>
  );
}

export function RealLifeProblems() {
  const ix = useStore((s) => s.ix);
  const [pid, setPid] = useState(PROBLEMS[0].id);
  const problem = PROBLEMS.find((p) => p.id === pid) ?? PROBLEMS[0];
  const cands = useMemo(() => (ix ? candidatesFor(ix, problem) : []), [ix, problem]);
  return (
    <div className="space-y-3">
      <div className="ak-tool-problems">
        {PROBLEMS.map((p) => (
          <button
            key={p.id}
            type="button"
            className={p.id === pid ? "on" : ""}
            onClick={() => setPid(p.id)}
          >
            {p.title}
          </button>
        ))}
      </div>
      <div className="ak-tool-card">
        <b>{problem.title}</b>
        <p className="ak-muted">In real life: {problem.life}</p>
        <p>
          Use{" "}
          {problem.kinds.map((k, i) => (
            <span key={k}>
              {i > 0 && " or "}
              <b>{DSA_LABEL[k]}</b>
            </span>
          ))}
          . {problem.how}
        </p>
        <div className="ak-section-title mt-2">In this project</div>
        {cands.length ? (
          cands.map((c) => (
            <Row
              key={c.id}
              id={c.id}
              name={c.name}
              where={c.path}
              chip={c.found ? "uses it" : "name match, check it"}
              yes={c.found}
            />
          ))
        ) : (
          <p className="ak-muted">
            Nothing here looks like this problem yet. A good place to practise: add it as a feature.
          </p>
        )}
      </div>
    </div>
  );
}

export function SlowSpots() {
  const ix = useStore((s) => s.ix);
  const hot = useMemo(() => (ix ? hotSpots(ix) : []), [ix]);
  if (!hot.length)
    return <p className="ak-muted">No deeply nested or quadratic functions were found.</p>;
  return (
    <div className="ak-tool-card">
      <p className="ak-muted">
        Functions whose loops nest or whose cost grows fast with the input. A hash map or a sort
        first often turns O(N²) into O(N) or O(N log N).
      </p>
      {hot.map((h) => (
        <Row key={h.fn.id} id={h.fn.id} name={h.fn.name} where={h.path} chip={h.why} />
      ))}
    </div>
  );
}
