import { useEffect, useState } from "react";
import { readSource } from "../lib/backend";
import { useStore } from "../store";

/** The few lines of code behind a step, so a run shows what actually executed. */
export function CodeGlimpse({ proof, lines = 8 }: { proof: string[]; lines?: number }) {
  const root = useStore((s) => s.root);
  const loc = proof.map((p) => /^(.+):(\d+)$/.exec(p)).find(Boolean);
  const path = loc?.[1];
  const line = loc ? Number(loc[2]) : 0;
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    setText(null);
    if (!root || !path) return;
    let live = true;
    readSource(root, path)
      .then((src) => {
        if (!live) return;
        const all = src.split("\n");
        const from = Math.max(0, line - 2);
        setText(
          all
            .slice(from, from + lines)
            .map((l, i) => `${String(from + i + 1).padStart(3)}  ${l}`)
            .join("\n"),
        );
      })
      .catch(() => live && setText(null));
    return () => {
      live = false;
    };
  }, [root, path, line, lines]);
  if (!text) return null;
  return <pre className="ak-sys-glimpse ak-mono">{text}</pre>;
}
