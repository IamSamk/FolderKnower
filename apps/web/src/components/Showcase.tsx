"use client";

import { useEffect, useRef, useState } from "react";

const TABS = [
  {
    id: "grade",
    label: "Grade",
    src: "/shots/grade.webp",
    alt: "FolderKnower reading itself: grade B, integrity 84 out of 100, with the six scores listed",
    title: "One grade for the whole codebase",
    desc: "Six scores add up to a grade from A to D: correctness, complexity, size, modularity, tests and your own expectations. Click one to see the exact functions that cost points. The same code always gets the same score.",
  },
  {
    id: "walkthrough",
    label: "Walkthrough",
    src: "/shots/walkthrough.webp",
    alt: "The guided walkthrough follows a button click through the proxy and the route to the cache",
    title: "A guided walk from a click to the data",
    desc: "Pick a button. The map plays each step in order, from the handler through the API call and route to the table, and shows the real code line for every step.",
  },
  {
    id: "codemap",
    label: "Code map",
    src: "/shots/codemap.webp",
    alt: "The Code map showing four tiers: Frontend, Backend, Storage and Shared, joined by call counts",
    title: "Tiers, then packages, then functions",
    desc: "Zoom in from four tiers to one function. The Ctrl+K box asks about whatever you selected, and the answer comes back as a proposal you can read before anything changes.",
  },
  {
    id: "er",
    label: "ER diagram",
    src: "/shots/er-diagram.webp",
    alt: "A 122-table database drawn as grouped boxes joined by foreign keys",
    title: "Database diagrams, grouped so they stay readable",
    desc: "122 tables, 14 views and 14 triggers fit on one screen because tables are grouped by how they link. Export any diagram as PNG or Mermaid.",
  },
] as const;

const MS = 6500;

export function Showcase() {
  const [i, setI] = useState(0);
  const [paused, setPaused] = useState(false);
  const [still, setStill] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    setStill(window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  }, []);

  useEffect(() => {
    if (paused || still) return;
    timer.current = setTimeout(() => setI((n) => (n + 1) % TABS.length), MS);
    return () => {
      if (timer.current) clearTimeout(timer.current);
    };
  }, [i, paused, still]);

  const tab = TABS[i];

  return (
    <div
      role="group"
      aria-label="App screenshots carousel"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
    >
      <div role="tablist" aria-label="App screenshots" className="flex flex-wrap gap-3 mb-6">
        {TABS.map((t, n) => (
          <button
            key={t.id}
            type="button"
            role="tab"
            aria-selected={n === i}
            onClick={() => setI(n)}
            className={`ak-btn relative overflow-hidden ${n === i ? "ak-btn-accent" : ""}`}
          >
            <span>{t.label}</span>
            {n === i && !still && (
              <span
                key={`${i}-${paused}`}
                aria-hidden="true"
                className="ak-progress"
                style={{
                  animationDuration: `${MS}ms`,
                  animationPlayState: paused ? "paused" : "running",
                }}
              />
            )}
          </button>
        ))}
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-8 items-start">
        <div className="lg:col-span-4 order-2 lg:order-1">
          <h3 className="text-2xl font-extrabold tracking-tight text-[var(--ink)] mb-3">
            {tab.title}
          </h3>
          <p className="text-[var(--ink-2)] font-medium leading-relaxed">{tab.desc}</p>
        </div>

        <div className="lg:col-span-8 order-1 lg:order-2">
          <div className="ak-card p-0 overflow-hidden">
            <div className="flex items-center gap-2 px-4 py-2.5 border-b-[2.5px] border-[var(--line)] bg-[var(--surface-2)]">
              <span className="w-2.5 h-2.5 rounded-full border-2 border-[var(--line)]" />
              <span className="w-2.5 h-2.5 rounded-full border-2 border-[var(--line)]" />
              <span className="w-2.5 h-2.5 rounded-full border-2 border-[var(--line)]" />
              <span className="ml-2 font-mono text-xs font-bold text-[var(--ink-3)]">
                FolderKnower
              </span>
            </div>
            <div className="relative aspect-[5/3] bg-white">
              {TABS.map((t, n) => (
                // biome-ignore lint/performance/noImgElement: static webp, no optimizer needed
                <img
                  key={t.id}
                  src={t.src}
                  alt={t.alt}
                  width={1600}
                  height={960}
                  loading={n === 0 ? "eager" : "lazy"}
                  className={`ak-shot absolute inset-0 w-full h-full object-cover object-top ${
                    n === i ? "ak-shot-on" : ""
                  }`}
                />
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
