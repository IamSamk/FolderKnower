// Storage tab: any folder sorted like a file explorer (WinDirStat, `tree`). A size map you can
// open folder by folder, a breakdown by kind and by type, and the largest files. Nothing here
// parses files: videos, PDFs, archives, datasets and models are detected and measured only.

import { motion } from "motion/react";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  type FileKind,
  human,
  isStorage,
  KIND_ORDER,
  KIND_TITLE,
  kindColor,
  SUPPORT_TITLE,
  type Survey,
  storageSurvey,
  type Tile,
} from "../lib/storage";
import { squarify } from "../lib/treemap";
import { useStore } from "../store";
import "./storage.css";

function useSize() {
  const ref = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) =>
      setSize({ w: Math.floor(e.contentRect.width), h: Math.floor(e.contentRect.height) }),
    );
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, size] as const;
}

function pct(part: number, whole: number): string {
  if (!whole) return "0%";
  const p = (part / whole) * 100;
  return p < 1 ? "<1%" : `${Math.round(p)}%`;
}

function Treemap({
  trail,
  onOpen,
  only,
}: {
  trail: Tile[];
  onOpen: (t: Tile) => void;
  only: FileKind | null;
}) {
  const [ref, { w, h }] = useSize();
  const here = trail[trail.length - 1];
  const tiles = useMemo(
    () =>
      squarify(
        (here.children ?? []).map((t) => ({ ...t, value: t.bytes })),
        { x: 0, y: 0, w, h },
      ),
    [here, w, h],
  );
  return (
    <div className="st-map" ref={ref}>
      {tiles.map((t) => {
        const dim = only !== null && t.kind !== only;
        const room = t.w > 70 && t.h > 38;
        const open = Boolean(t.children?.length);
        return (
          <motion.button
            key={`${here.path}/${t.name}`}
            type="button"
            className={`st-tile${open ? " folder" : ""}${dim ? " dim" : ""}`}
            style={{ background: kindColor(t.kind) }}
            initial={{ opacity: 0, x: t.x, y: t.y, width: t.w, height: t.h }}
            animate={{ opacity: 1, x: t.x, y: t.y, width: t.w, height: t.h }}
            transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }}
            disabled={!open}
            onClick={() => open && onOpen(t)}
            title={`${t.name}\n${human(t.bytes)} in ${t.files} file${t.files === 1 ? "" : "s"}\n${KIND_TITLE[t.kind]}`}
          >
            {room && (
              <span className="st-tile-text">
                <b>{t.name}</b>
                <i>{human(t.bytes)}</i>
              </span>
            )}
          </motion.button>
        );
      })}
    </div>
  );
}

export function StorageView() {
  const root = useStore((s) => s.root);
  const [data, setData] = useState<Survey | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [trail, setTrail] = useState<Tile[]>([]);
  const [only, setOnly] = useState<FileKind | null>(null);

  useEffect(() => {
    if (!root) return;
    let live = true;
    setData(null);
    setErr(null);
    storageSurvey(root).then(
      (s) => {
        if (!live) return;
        setData(s);
        setTrail([s.tree]);
      },
      (e) => live && setErr(String(e)),
    );
    return () => {
      live = false;
    };
  }, [root]);

  if (err) return <section className="st-view st-note">{err}</section>;
  if (!data) return <section className="st-view st-note">Measuring every file…</section>;
  const kinds = [...data.kinds].sort(
    (a, b) => b.bytes - a.bytes || KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind),
  );
  const here = trail[trail.length - 1] ?? data.tree;
  const codeOnly = data.storageBytes === 0;
  return (
    <section className="st-view" aria-label="Storage">
      <header className="st-head">
        <div>
          <h2>
            {data.files.toLocaleString()} files, {human(data.bytes)}
          </h2>
          <p>
            {codeOnly
              ? "Only code, config and docs here. The Code map shows them."
              : `${pct(data.storageBytes, data.bytes)} of the space is storage and assets: media, data, models, archives. Code, config and docs are in the Code map. These files get a size, not a map.`}
          </p>
          {data.truncated && <p className="st-warn">{data.truncated}</p>}
        </div>
      </header>

      <div className="st-bar" role="img" aria-label="Space by kind">
        {kinds.map((k) => (
          <motion.span
            key={k.kind}
            layout
            style={{ background: kindColor(k.kind), flexGrow: k.bytes }}
            className={only && only !== k.kind ? "dim" : ""}
          />
        ))}
      </div>
      <div className="st-legend">
        {kinds.map((k) => (
          <button
            key={k.kind}
            type="button"
            className={`st-chip${only === k.kind ? " on" : ""}${isStorage(k.kind) ? "" : " quiet"}`}
            onClick={() => setOnly(only === k.kind ? null : k.kind)}
            aria-pressed={only === k.kind}
          >
            <span className="st-dot" style={{ background: kindColor(k.kind) }} />
            {KIND_TITLE[k.kind]}
            <em>
              {human(k.bytes)} · {k.files.toLocaleString()}
            </em>
          </button>
        ))}
      </div>

      <nav className="st-crumbs" aria-label="Folder">
        {trail.map((t, i) => (
          <button
            key={t.path || "root"}
            type="button"
            disabled={i === trail.length - 1}
            onClick={() => setTrail(trail.slice(0, i + 1))}
          >
            {i === 0 ? data.tree.name : t.name}
          </button>
        ))}
        <span>
          {human(here.bytes)} · {here.files.toLocaleString()} files
        </span>
      </nav>
      <Treemap trail={trail} only={only} onOpen={(t) => setTrail([...trail, t])} />

      <div className="st-cols">
        <div>
          <h3>By type</h3>
          <table className="st-table">
            <tbody>
              {data.types
                .filter((t) => !only || t.kind === only)
                .slice(0, 20)
                .map((t) => (
                  <tr key={t.ext}>
                    <td>
                      <span className="st-dot" style={{ background: kindColor(t.kind) }} />
                      <code>.{t.ext}</code>
                    </td>
                    <td>{t.label}</td>
                    <td className="st-support">{SUPPORT_TITLE[t.support]}</td>
                    <td className="num">{human(t.bytes)}</td>
                    <td className="num">{t.files.toLocaleString()}</td>
                  </tr>
                ))}
            </tbody>
          </table>
        </div>
        <div>
          <h3>Largest files</h3>
          <table className="st-table">
            <tbody>
              {data.largest
                .filter((f) => !only || f.kind === only)
                .slice(0, 15)
                .map((f) => (
                  <tr key={f.path}>
                    <td className="path" title={f.path}>
                      {f.path}
                    </td>
                    <td className="num">{human(f.bytes)}</td>
                  </tr>
                ))}
            </tbody>
          </table>
          {Object.keys(data.skippedDirs).length > 0 && (
            <p className="st-skipped">
              Left out, not measured: {Object.keys(data.skippedDirs).join(", ")}. They are
              dependencies, build output or version history.
            </p>
          )}
        </div>
      </div>
    </section>
  );
}
