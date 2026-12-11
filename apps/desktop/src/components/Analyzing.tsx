import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import type { Progress } from "../lib/backend";
import { useStore } from "../store";

const STAGES: { key: Progress["stage"]; label: string }[] = [
  { key: "scan", label: "Searching" },
  { key: "parse", label: "Reading code" },
  { key: "link", label: "Connecting" },
  { key: "classify", label: "Understanding" },
  { key: "assemble", label: "Drawing" },
];

function clock(ms: number) {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Elapsed time, and time left once parsing reports how far along it is. */
function useTimes() {
  const run = useStore((s) => s.run);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(t);
  }, []);
  if (!run) return { elapsed: "0:00", left: null as string | null };
  const elapsed = now - run.startedAt;
  let left: string | null = null;
  if (run.parseAt && run.total > 0 && run.done > 0 && run.done < run.total) {
    const rate = run.done / Math.max(1, now - run.parseAt);
    if (now - run.parseAt > 2000) left = clock((run.total - run.done) / rate);
  }
  return { elapsed: clock(elapsed), left };
}

export function Analyzing() {
  const log = useStore((s) => s.log);
  const cancel = useStore((s) => s.cancel);
  const run = useStore((s) => s.run);
  const { elapsed, left } = useTimes();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") cancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [cancel]);
  const root = useStore((s) => s.root);
  const current = log[log.length - 1]?.stage ?? "scan";
  const idx = STAGES.findIndex((s) => s.key === current);
  return (
    <div className="ak-welcome">
      <div className="ak-aurora" />
      <div className="relative z-10 w-[640px] max-w-[92vw]">
        <div className="ak-muted mb-1 text-[12px] tracking-wide uppercase">Analyzing</div>
        <div className="ak-mono mb-6 truncate text-[15px]">
          {root?.startsWith("demo:") ? "demo / fullstack-todo" : root}
        </div>
        <div className="mb-6 flex gap-2">
          {STAGES.map((s, i) => (
            <div key={s.key} className="flex-1">
              <div className="ak-stagebar">
                <motion.div
                  className="ak-stagebar-fill"
                  initial={{ width: 0 }}
                  animate={{
                    width: i < idx || current === "done" ? "100%" : i === idx ? "60%" : "0%",
                  }}
                  transition={{ duration: 0.5 }}
                />
              </div>
              <div
                className={`mt-1.5 text-[11.5px] ${i <= idx || current === "done" ? "" : "ak-muted"}`}
              >
                {s.label}
              </div>
            </div>
          ))}
        </div>
        <div className="mb-4 flex items-center justify-between text-[12.5px]">
          <div className="ak-muted ak-mono">
            {elapsed} elapsed
            {left ? ` · about ${left} left` : ""}
            {run && run.total > 0 && current === "parse" ? ` · ${run.done}/${run.total} files` : ""}
          </div>
          <button type="button" className="ak-btn" onClick={cancel}>
            Cancel <span className="ak-muted">Esc</span>
          </button>
        </div>
        <div className="ak-narration">
          <AnimatePresence initial={false}>
            {log.slice(-9).map((l) => (
              <motion.div
                key={l.id}
                layout
                initial={{ opacity: 0, y: 10, filter: "blur(4px)" }}
                animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
                exit={{ opacity: 0 }}
                transition={{ duration: 0.35 }}
                className="ak-narration-line"
              >
                <span className="ak-narration-stage">{l.stage}</span>
                <span>{l.text}</span>
              </motion.div>
            ))}
          </AnimatePresence>
          <div className="ak-caret" />
        </div>
      </div>
    </div>
  );
}
