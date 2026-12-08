import { Focus, KeyRound, Link2 } from "lucide-react";
import { Fragment, useMemo } from "react";
import { useStore } from "../../store";
import { CodeView } from "../CodeView";
import { describeLink, type ErEntity, type ErLink, type ErModel } from "./model";
import { KIND_COLOR, KIND_LABEL, KindIcon } from "./nodes";

/** Turn `name` spans in a sentence into buttons that jump to that entity. */
function Sentence({
  text,
  model,
  onPick,
}: {
  text: string;
  model: ErModel;
  onPick: (id: string) => void;
}) {
  const byName = useMemo(() => {
    const m = new Map<string, string>();
    for (const e of model.entities.values()) m.set(e.name, e.id);
    return m;
  }, [model]);
  const parts = text.split("`");
  return (
    <p className="er-sentence">
      {parts.map((p, i) => {
        // biome-ignore lint/suspicious/noArrayIndexKey: static split
        const k = i;
        if (i % 2 === 0) return <Fragment key={k}>{p}</Fragment>;
        const id = byName.get(p);
        return id ? (
          <button key={k} type="button" className="er-ref" onClick={() => onPick(id)}>
            {p}
          </button>
        ) : (
          <code key={k}>{p}</code>
        );
      })}
    </p>
  );
}

function Pick({
  id,
  model,
  onPick,
  note,
}: {
  id: string;
  model: ErModel;
  onPick: (id: string) => void;
  note?: string;
}) {
  const e = model.entities.get(id);
  if (!e) return null;
  return (
    <button type="button" className="er-pick" onClick={() => onPick(id)}>
      <span className="er-pick-ico" style={{ background: KIND_COLOR[e.kind] }}>
        <KindIcon kind={e.kind} size={12} />
      </span>
      <span className="er-pick-name">{e.name}</span>
      <span className="er-pick-note">{note ?? KIND_LABEL[e.kind]}</span>
    </button>
  );
}

export function Detail({
  model,
  entity: e,
  onPick,
  onFocus,
}: {
  model: ErModel;
  entity: ErEntity;
  onPick: (id: string) => void;
  onFocus: (id: string) => void;
}) {
  const root = useStore((s) => s.root);
  const name = (id: string) => model.entities.get(id)?.name ?? id;
  const out = model.links.filter((l) => l.from === e.id && l.kind === "fk");
  const inn = model.links.filter((l) => l.to === e.id && l.kind === "fk");
  const of = (kind: ErLink["kind"], side: "from" | "to") =>
    model.links.filter((l) => l.kind === kind && l[side] === e.id);
  const o = e.obj;
  const isTable = e.kind === "table" || e.kind === "document" || e.kind === "schema";
  const path = e.fileId.replace(/^file:/, "");
  const defLines = o
    ? Math.min(o.sql.split("\n").length + 2, 60)
    : Math.min(e.fields.length + 4, 40);

  return (
    <div className="er-d">
      <div className="er-d-head" style={{ background: KIND_COLOR[e.kind] }}>
        <KindIcon kind={e.kind} size={16} />
        <div>
          <div className="er-d-title">{e.name}</div>
          <div className="er-d-sub">
            {KIND_LABEL[e.kind]} · {e.framework}
          </div>
        </div>
      </div>
      <div className="er-d-body">
        <button type="button" className="ak-btn er-d-focus" onClick={() => onFocus(e.id)}>
          <Focus size={14} strokeWidth={2.4} /> Show only what touches it
        </button>

        {o && <p className="er-d-summary">{o.summary}</p>}

        {o?.kind === "trigger" && (
          <section>
            <h4>Fires when</h4>
            <dl className="er-kv">
              <dt>Timing</dt>
              <dd>{o.timing?.toLowerCase()} the change</dd>
              <dt>Event</dt>
              <dd>{(o.events ?? []).join(", ").toLowerCase() || "any"}</dd>
              <dt>Scope</dt>
              <dd>{o.level === "STATEMENT" ? "once per statement" : "once per row"}</dd>
              {o.when && (
                <>
                  <dt>Only if</dt>
                  <dd>
                    <code>{o.when}</code>
                  </dd>
                </>
              )}
            </dl>
          </section>
        )}

        {isTable && (
          <section>
            <h4>How it connects</h4>
            {out.length + inn.length === 0 && (
              <p className="er-none">No keys link this table to another one in the code.</p>
            )}
            {out.map((l) => (
              <Sentence
                key={l.id}
                text={describeLink(l, name).forward}
                model={model}
                onPick={onPick}
              />
            ))}
            {inn.map((l) => (
              <Sentence
                key={l.id}
                text={describeLink(l, name).back}
                model={model}
                onPick={onPick}
              />
            ))}
          </section>
        )}

        {isTable && (
          <section>
            <h4>Columns ({e.fields.length})</h4>
            <ul className="er-cols">
              {e.fields.map((f) => (
                <li key={f.name}>
                  <span className="er-cols-ico">
                    {f.pk ? (
                      <KeyRound size={12} strokeWidth={2.5} />
                    ) : f.fk ? (
                      <Link2 size={12} strokeWidth={2.5} />
                    ) : null}
                  </span>
                  <span className="er-cols-name">{f.name}</span>
                  <span className="er-cols-type">{f.type?.toLowerCase()}</span>
                  <span className="er-cols-flags">
                    {f.pk && <i>PK</i>}
                    {f.fk && <i>FK</i>}
                    {f.unique && !f.pk && <i>UQ</i>}
                    {!f.nullable && !f.pk && <i>NN</i>}
                    {f.onDelete && <i title="on delete">del {f.onDelete}</i>}
                  </span>
                </li>
              ))}
            </ul>
          </section>
        )}

        {e.kind === "view" && (
          <section>
            <h4>Columns ({e.fields.length})</h4>
            <p className="er-colchips">
              {e.fields.map((f) => (
                <code key={f.name}>{f.name}</code>
              ))}
            </p>
          </section>
        )}

        {isTable && of("fires", "from").length > 0 && (
          <section>
            <h4>Triggers on it</h4>
            {of("fires", "from").map((l) => (
              <Pick key={l.id} id={l.to} model={model} onPick={onPick} note={l.label} />
            ))}
          </section>
        )}
        {isTable && of("writes", "to").length > 0 && (
          <section>
            <h4>Changed by</h4>
            {of("writes", "to").map((l) => (
              <Pick key={l.id} id={l.from} model={model} onPick={onPick} />
            ))}
          </section>
        )}
        {isTable && of("reads", "from").length > 0 && (
          <section>
            <h4>Feeds</h4>
            {of("reads", "from").map((l) => (
              <Pick key={l.id} id={l.to} model={model} onPick={onPick} />
            ))}
          </section>
        )}

        {o && o.kind !== "trigger" && of("runs", "to").length > 0 && (
          <section>
            <h4>Fired by</h4>
            {of("runs", "to").map((l) => (
              <Pick key={l.id} id={l.from} model={model} onPick={onPick} />
            ))}
          </section>
        )}
        {o && o.on && (
          <section>
            <h4>Attached to</h4>
            <Pick id={o.on} model={model} onPick={onPick} />
          </section>
        )}
        {o?.runs && (
          <section>
            <h4>Runs</h4>
            <Pick id={o.runs} model={model} onPick={onPick} />
          </section>
        )}
        {o && (o.writes ?? []).length > 0 && (
          <section>
            <h4>Writes</h4>
            {(o.writes ?? []).map((t) => (
              <Pick key={t} id={t} model={model} onPick={onPick} />
            ))}
          </section>
        )}
        {o && (o.reads ?? []).length > 0 && (
          <section>
            <h4>{o.kind === "view" ? "Built from" : "Reads"}</h4>
            {(o.reads ?? []).map((t) => (
              <Pick key={t} id={t} model={model} onPick={onPick} />
            ))}
          </section>
        )}

        <section>
          <h4>
            Definition{" "}
            <span className="er-where">
              {path}:{e.line}
            </span>
          </h4>
          {root && <CodeView root={root} path={path} range={[e.line, e.line + defLines]} />}
        </section>
      </div>
    </div>
  );
}
