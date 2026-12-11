// "Know your computer" (Settings menu): facts about this machine and what it can run.
// Separate from Live, which only follows the project's own processes while it runs.

import { Cpu, HardDrive, MemoryStick } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { fmtBytes } from "../lib/insights";
import { type SystemSnapshot, systemSnapshot } from "../lib/telemetry";
import { KvCalculator } from "./insights/KvCache";

function Tile({
  icon,
  label,
  value,
  note,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  note: ReactNode;
}) {
  return (
    <div className="ak-about-tile">
      <div className="ak-about-label">
        {icon}
        {label}
      </div>
      <div className="ak-about-value">{value}</div>
      <div className="ak-about-note">{note}</div>
    </div>
  );
}

export function AboutSystem() {
  const [snap, setSnap] = useState<SystemSnapshot | null>(null);
  useEffect(() => {
    void systemSnapshot()
      .then(setSnap)
      .catch(() => undefined);
  }, []);
  const usedPct = snap
    ? Math.round(((snap.totalMemory - snap.availableMemory) / snap.totalMemory) * 100)
    : 0;
  return (
    <div className="ak-insights-body">
      <div className="ak-about">
        <header className="ak-about-head">
          <h2>Know your computer</h2>
          <p>
            What this machine has, and which AI models it can run. Read once, locally; nothing
            leaves your computer. To watch your project's own processes, use the Live tab.
          </p>
        </header>
        <section className="ak-card">
          <div className="ak-section-title">This computer</div>
          {snap ? (
            <>
              <div className="ak-about-tiles">
                <Tile
                  icon={<Cpu size={15} strokeWidth={2} />}
                  label="Processor"
                  value={snap.cpuBrand || "CPU"}
                  note={`${snap.physicalCores ? `${snap.physicalCores} cores, ` : ""}${snap.cpus.length} threads`}
                />
                <Tile
                  icon={<MemoryStick size={15} strokeWidth={2} />}
                  label="Memory"
                  value={fmtBytes(snap.totalMemory)}
                  note={`${fmtBytes(snap.availableMemory)} free right now`}
                />
                <Tile
                  icon={<HardDrive size={15} strokeWidth={2} />}
                  label="System"
                  value={snap.os}
                  note={`${fmtBytes(snap.totalSwap)} swap (disk used as spare memory)`}
                />
              </div>
              <div className="ak-about-mem">
                <div className="ak-about-membar" aria-hidden>
                  <span style={{ width: `${usedPct}%` }} />
                </div>
                <div className="ak-about-memlegend">
                  <span>
                    {fmtBytes(snap.totalMemory - snap.availableMemory)} in use ({usedPct}%)
                  </span>
                  <span>{fmtBytes(snap.availableMemory)} free</span>
                </div>
              </div>
            </>
          ) : (
            <p className="ak-muted text-[13px]">Reading this computer's specs…</p>
          )}
        </section>
        <section className="ak-card">
          <div className="ak-section-title">Will a model fit on this computer?</div>
          <p className="ak-muted mb-3 text-[12.5px]">
            Pick a model and a context size. The verdict compares what it needs with the memory free
            right now. Graphics-card memory is not measured yet.
          </p>
          <KvCalculator ramBytes={snap?.totalMemory} freeBytes={snap?.availableMemory} />
        </section>
      </div>
    </div>
  );
}
