// The ER model: entities (tables, views, triggers, procedures), the links between them,
// cardinality for crow's-foot ends, and an automatic grouping that keeps 60+ tables readable.

import type { DataModel, DbObject, RelationKind } from "../../gen";
import type { Indexed } from "../../lib/graph";

export type EntityKind =
  | "table"
  | "schema"
  | "document"
  | "view"
  | "trigger"
  | "function"
  | "procedure";

export interface ErField {
  name: string;
  type?: string;
  pk: boolean;
  fk: boolean;
  nullable: boolean;
  unique: boolean;
  onDelete?: string;
  /** `table.column` as written in the source. */
  references?: string;
}

export interface ErEntity {
  id: string;
  name: string;
  kind: EntityKind;
  framework: string;
  fileId: string;
  line: number;
  fields: ErField[];
  model?: DataModel;
  obj?: DbObject;
  group: string;
}

/** Which crow's-foot end to draw. */
export type End = "one" | "zeroOne" | "many" | "zeroMany" | "none";

export type LinkKind = "fk" | "mirror" | "fires" | "runs" | "writes" | "reads";

export interface ErLink {
  id: string;
  kind: LinkKind;
  from: string;
  to: string;
  fromCol?: string;
  toCol?: string;
  /** End drawn at `from` (the child, for a foreign key) and at `to` (the parent). */
  fromEnd: End;
  toEnd: End;
  onDelete?: string;
  label?: string;
}

export interface ErGroup {
  id: string;
  name: string;
  members: string[];
  links: number;
}

export interface ErModel {
  entities: Map<string, ErEntity>;
  links: ErLink[];
  groups: ErGroup[];
  counts: {
    tables: number;
    schemas: number;
    views: number;
    triggers: number;
    routines: number;
    fks: number;
  };
}

export interface ErOptions {
  triggers: boolean;
  views: boolean;
  schemas: boolean;
}

const KIND_OF: Record<string, EntityKind> = {
  table: "table",
  schema: "schema",
  document: "document",
};

function fieldOf(m: DataModel, f: DataModel["fields"][number]): ErField {
  return {
    name: f.name,
    type: f.type,
    pk: f.primaryKey,
    fk: !!f.references || m.relations.some((r) => r.via === f.name),
    nullable: f.nullable,
    unique: !!f.unique,
    onDelete: f.onDelete,
    references: f.references,
  };
}

const CARD_OPT: Record<RelationKind, boolean> = {
  many_to_one: false,
  one_to_many: false,
  one_to_one: false,
  many_to_many: false,
};
void CARD_OPT;

export function buildErModel(ix: Indexed, opt: ErOptions): ErModel {
  const g = ix.g;
  const entities = new Map<string, ErEntity>();
  const links: ErLink[] = [];
  const models = g.dataModels.filter((m) => (m.kind === "schema" ? opt.schemas : true));
  for (const m of models) {
    entities.set(m.id, {
      id: m.id,
      name: m.table && m.table !== m.name ? m.table : m.name,
      kind: KIND_OF[m.kind] ?? "table",
      framework: m.framework,
      fileId: m.fileId,
      line: m.line,
      fields: m.fields.map((f) => fieldOf(m, f)),
      model: m,
      group: "",
    });
  }
  const objs = (g.dbObjects ?? []).filter((o) => (o.kind === "view" ? opt.views : opt.triggers));
  for (const o of objs) {
    entities.set(o.id, {
      id: o.id,
      name: o.name,
      kind: o.kind,
      framework: o.source ?? "sql",
      fileId: o.fileId,
      line: o.line,
      fields:
        o.kind === "view"
          ? (o.columns ?? []).map((c) => ({
              name: c,
              pk: false,
              fk: false,
              nullable: false,
              unique: false,
            }))
          : [],
      obj: o,
      group: "",
    });
  }

  // ---- foreign keys and ORM relations
  const seen = new Set<string>();
  const push = (l: Omit<ErLink, "id">) => {
    const id = `${l.kind}:${l.from}>${l.to}:${l.fromCol ?? ""}`;
    if (seen.has(id) || !entities.has(l.from) || !entities.has(l.to)) return;
    seen.add(id);
    links.push({ ...l, id });
  };
  for (const m of models) {
    for (const r of m.relations) {
      const target = ix.models.get(r.target);
      if (!target || !entities.has(target.id)) continue;
      if (r.kind === "one_to_many") {
        // Skip when the other side owns the column: it is drawn from there.
        if (target.relations.some((x) => x.target === m.id && x.kind !== "one_to_many")) continue;
        push({
          kind: "fk",
          from: target.id,
          to: m.id,
          fromEnd: "zeroMany",
          toEnd: "one",
          label: r.via,
        });
        continue;
      }
      const col = m.fields.find((f) => f.name === r.via);
      const refCol = col?.references?.split(".")[1];
      const toCol =
        target.fields.find((f) => f.name === refCol)?.name ??
        target.fields.find((f) => f.primaryKey)?.name;
      if (r.kind === "many_to_many") {
        push({
          kind: "fk",
          from: m.id,
          to: target.id,
          fromEnd: "zeroMany",
          toEnd: "zeroMany",
          label: r.via,
        });
        continue;
      }
      const optional = col?.nullable ?? true;
      const one = r.kind === "one_to_one";
      push({
        kind: "fk",
        from: m.id,
        to: target.id,
        fromCol: col?.name,
        toCol,
        fromEnd: one ? (optional ? "zeroOne" : "one") : optional ? "zeroMany" : "many",
        toEnd: optional ? "zeroOne" : "one",
        onDelete: col?.onDelete,
        label: r.via,
      });
    }
    if (m.kind === "schema")
      for (const t of m.mirrors)
        push({
          kind: "mirror",
          from: m.id,
          to: t,
          fromEnd: "none",
          toEnd: "none",
          label: "mirrors",
        });
  }
  const fks = links.filter((l) => l.kind === "fk").length;

  // ---- views, triggers, procedures
  for (const o of objs) {
    if (o.kind === "view") {
      for (const t of o.reads ?? [])
        push({ kind: "reads", from: t, to: o.id, fromEnd: "none", toEnd: "none", label: "feeds" });
      continue;
    }
    if (o.on)
      push({
        kind: "fires",
        from: o.on,
        to: o.id,
        fromEnd: "none",
        toEnd: "none",
        label: [o.timing, (o.events ?? []).join("/")].filter(Boolean).join(" ").toLowerCase(),
      });
    if (o.runs)
      push({ kind: "runs", from: o.id, to: o.runs, fromEnd: "none", toEnd: "none", label: "runs" });
    for (const t of o.writes ?? [])
      push({ kind: "writes", from: o.id, to: t, fromEnd: "none", toEnd: "none", label: "writes" });
    // A trigger shows what its function reads through the function node, not twice.
    if (!o.runs)
      for (const t of o.reads ?? [])
        if (t !== o.on)
          push({
            kind: "reads",
            from: t,
            to: o.id,
            fromEnd: "none",
            toEnd: "none",
            label: "reads",
          });
  }

  const groups = group(entities, links);
  const count = (k: EntityKind[]) =>
    [...entities.values()].filter((e) => k.includes(e.kind)).length;
  return {
    entities,
    links,
    groups,
    counts: {
      tables: count(["table", "document"]),
      schemas: count(["schema"]),
      views: count(["view"]),
      triggers: count(["trigger"]),
      routines: count(["function", "procedure"]),
      fks,
    },
  };
}

// ---------- grouping ----------

function firstToken(name: string): string {
  const t = name.split(/[_\-.]/)[0] ?? name;
  const camel = t.match(/^[a-z]+|^[A-Z][a-z]+/);
  return (camel?.[0] ?? t).toLowerCase();
}

function humanize(s: string): string {
  const w = s.replace(/([a-z])([A-Z])/g, "$1 $2").replace(/[_-]+/g, " ");
  return w.charAt(0).toUpperCase() + w.slice(1);
}

export const GROUP_MIN_TABLES = 18;

function group(entities: Map<string, ErEntity>, links: ErLink[]): ErGroup[] {
  const core = [...entities.values()].filter(
    (e) => e.kind === "table" || e.kind === "document" || e.kind === "schema",
  );
  const ids = core.map((e) => e.id).sort();
  if (core.length < GROUP_MIN_TABLES) {
    for (const e of entities.values()) e.group = "all";
    return [];
  }
  const adj = new Map<string, Map<string, number>>(ids.map((i) => [i, new Map()]));
  const add = (a: string, b: string, w: number) => {
    if (a === b || !adj.has(a) || !adj.has(b)) return;
    adj.get(a)?.set(b, (adj.get(a)?.get(b) ?? 0) + w);
    adj.get(b)?.set(a, (adj.get(b)?.get(a) ?? 0) + w);
  };
  for (const l of links) if (l.kind === "fk" || l.kind === "mirror") add(l.from, l.to, 1);
  // Shared name prefix (`billing_invoice`, `billing_plan`) is a strong hint.
  const byPrefix = new Map<string, string[]>();
  for (const e of core) {
    const t = firstToken(e.name);
    if (t.length >= 3 && e.name.length > t.length)
      byPrefix.set(t, [...(byPrefix.get(t) ?? []), e.id]);
  }
  for (const m of byPrefix.values())
    if (m.length >= 3) for (let i = 1; i < m.length; i++) add(m[0], m[i], 1.5);
  const deg = new Map(
    ids.map((i) => [i, [...(adj.get(i)?.values() ?? [])].reduce((a, b) => a + b, 0)]),
  );

  // Label propagation, hubs down-weighted so `users` does not swallow everything.
  const label = new Map(ids.map((i) => [i, i]));
  for (let it = 0; it < 16; it++) {
    let changed = false;
    for (const id of ids) {
      const tally = new Map<string, number>([[label.get(id) as string, 0.01]]);
      for (const [n, w] of adj.get(id) ?? []) {
        const l = label.get(n) as string;
        tally.set(l, (tally.get(l) ?? 0) + w / Math.sqrt(deg.get(n) || 1));
      }
      let best = label.get(id) as string;
      let bw = -1;
      for (const [l, w] of [...tally].sort((a, b) => a[0].localeCompare(b[0])))
        if (w > bw + 1e-9) (best = l), (bw = w);
      if (best !== label.get(id)) {
        label.set(id, best);
        changed = true;
      }
    }
    if (!changed) break;
  }
  let comm = new Map<string, string[]>();
  for (const id of ids)
    comm.set(label.get(id) as string, [...(comm.get(label.get(id) as string) ?? []), id]);

  // Merge small groups into their best-connected neighbour; leave true loners together.
  const owner = () => new Map([...comm].flatMap(([k, v]) => v.map((i) => [i, k] as const)));
  const MAX_GROUPS = 12;
  for (;;) {
    const small = [...comm]
      .filter(([, v]) => v.length < 3 || comm.size > MAX_GROUPS)
      .sort((a, b) => a[1].length - b[1].length)[0];
    if (!small || comm.size <= 1) break;
    const own = owner();
    const score = new Map<string, number>();
    for (const id of small[1])
      for (const [n, w] of adj.get(id) ?? []) {
        const o = own.get(n) as string;
        if (o !== small[0]) score.set(o, (score.get(o) ?? 0) + w);
      }
    const target = [...score].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0]?.[0];
    if (!target) {
      // No links at all: park with the other loners.
      if (small[1].length >= 3 && comm.size <= MAX_GROUPS) break;
      const loners = [...comm].find(
        ([k, v]) => k !== small[0] && v.every((i) => (adj.get(i)?.size ?? 0) === 0),
      );
      if (!loners) {
        if (comm.size > MAX_GROUPS || small[1].length < 3) {
          // merge into the biggest group as a last resort
          const big = [...comm]
            .filter(([k]) => k !== small[0])
            .sort((a, b) => b[1].length - a[1].length)[0];
          if (!big) break;
          comm.set(big[0], [...big[1], ...small[1]]);
          comm.delete(small[0]);
          continue;
        }
        break;
      }
      comm.set(loners[0], [...loners[1], ...small[1]]);
      comm.delete(small[0]);
      continue;
    }
    comm.set(target, [...(comm.get(target) ?? []), ...small[1]]);
    comm.delete(small[0]);
  }
  comm = new Map([...comm].sort((a, b) => b[1].length - a[1].length || a[0].localeCompare(b[0])));

  const used = new Set<string>();
  const out: ErGroup[] = [];
  for (const [, members] of comm) {
    const tok = new Map<string, number>();
    for (const m of members) {
      const t = firstToken(entities.get(m)?.name ?? "");
      tok.set(t, (tok.get(t) ?? 0) + 1);
    }
    const [top, n] = [...tok].sort((a, b) => b[1] - a[1])[0] ?? ["", 0];
    const hub = [...members].sort((a, b) => (deg.get(b) ?? 0) - (deg.get(a) ?? 0))[0];
    let name =
      top.length >= 3 && n >= Math.max(3, members.length * 0.5)
        ? humanize(top)
        : humanize(entities.get(hub)?.name ?? "Group");
    if (members.every((m) => (adj.get(m)?.size ?? 0) === 0)) name = "Standalone";
    let u = name;
    for (let k = 2; used.has(u); k++) u = `${name} ${k}`;
    used.add(u);
    const id = `grp:${u}`;
    for (const m of members) (entities.get(m) as ErEntity).group = id;
    out.push({ id, name: u, members, links: 0 });
  }

  // Views and routines follow the table they are built on or fire on.
  const home = new Map<string, string>();
  for (const e of entities.values()) if (e.group) home.set(e.id, e.group);
  for (let round = 0; round < 3; round++)
    for (const l of links) {
      if (l.kind === "fk" || l.kind === "mirror") continue;
      const a = entities.get(l.from);
      const b = entities.get(l.to);
      if (!a || !b) continue;
      if (a.group && !b.group) b.group = a.group;
      else if (b.group && !a.group) a.group = b.group;
    }
  const fallback = out[0]?.id ?? "grp:Other";
  for (const e of entities.values()) if (!e.group) e.group = fallback;
  for (const g of out) {
    g.members = [...entities.values()].filter((e) => e.group === g.id).map((e) => e.id);
    g.links = links.filter(
      (l) => entities.get(l.from)?.group === g.id || entities.get(l.to)?.group === g.id,
    ).length;
  }
  return out;
}

// ---------- sentences ----------

const END_WORD: Record<End, string> = {
  one: "exactly one",
  zeroOne: "zero or one",
  many: "one or more",
  zeroMany: "zero or more",
  none: "",
};

export function describeLink(
  l: ErLink,
  name: (id: string) => string,
): { forward: string; back: string } {
  const a = name(l.from);
  const b = name(l.to);
  if (l.kind === "fk") {
    const col = l.fromCol ? ` through \`${l.fromCol}\`` : "";
    const del = l.onDelete
      ? ` Deleting the ${b} row ${l.onDelete === "cascade" ? "also deletes" : l.onDelete === "set null" ? "sets to null" : `triggers ${l.onDelete} on`} its ${a} rows.`
      : "";
    return {
      forward: `Each \`${a}\` row points to ${END_WORD[l.toEnd]} \`${b}\`${col}.${del}`,
      back: `Each \`${b}\` row can have ${END_WORD[l.fromEnd]} \`${a}\` rows${col}.`,
    };
  }
  const word: Record<string, [string, string]> = {
    mirror: [
      `\`${a}\` has the same shape as \`${b}\`.`,
      `\`${b}\` has the same shape as \`${a}\`.`,
    ],
    fires: [
      `\`${a}\` fires \`${b}\` (${l.label ?? ""}).`,
      `\`${b}\` fires on \`${a}\` (${l.label ?? ""}).`,
    ],
    runs: [`\`${a}\` runs \`${b}\`.`, `\`${b}\` is run by \`${a}\`.`],
    writes: [`\`${a}\` writes to \`${b}\`.`, `\`${b}\` is written by \`${a}\`.`],
    reads: [`\`${a}\` feeds \`${b}\`.`, `\`${b}\` reads \`${a}\`.`],
  };
  const w = word[l.kind] ?? ["", ""];
  return { forward: w[0], back: w[1] };
}

/** Entities within `hops` links of `id`, following links in both directions. */
export function neighbourhood(m: ErModel, id: string, hops: number): Set<string> {
  const keep = new Set([id]);
  let edge = [id];
  for (let h = 0; h < hops; h++) {
    const next: string[] = [];
    for (const l of m.links) {
      for (const [a, b] of [
        [l.from, l.to],
        [l.to, l.from],
      ]) {
        if (edge.includes(a) && !keep.has(b)) {
          keep.add(b);
          next.push(b);
        }
      }
    }
    edge = next;
  }
  return keep;
}
