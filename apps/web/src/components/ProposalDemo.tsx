/** Looping picture of the visual IDE: a question, a proposed box, a struck box, a better grade. */
export function ProposalDemo() {
  return (
    <div
      className="ak-card p-0 overflow-hidden"
      role="img"
      aria-label="Animation: a question typed over a function box, a green proposed box and arrow appear, an old box is struck out, and the grade rises from 84 to 87"
    >
      <div className="flex items-center justify-between px-4 py-2.5 border-b-[2.5px] border-[var(--line)] bg-[var(--surface-2)]">
        <span className="font-mono text-xs font-bold text-[var(--ink-3)]">
          Illustration: how a proposal looks
        </span>
        <span className="ak-grade font-mono text-xs font-extrabold">
          <span className="ak-grade-a">B 84</span>
          <span className="ak-grade-b">B 87</span>
        </span>
      </div>

      <div className="relative h-[300px] bg-dot-pattern overflow-hidden" aria-hidden="true">
        <div className="ak-demo-box absolute left-[6%] top-[38%] px-4 py-3 bg-[var(--surface)] border-[2.5px] border-[var(--line)] rounded-[var(--r-sm)] shadow-[var(--sh-sm)]">
          <div className="font-mono text-sm font-bold">load_config()</div>
          <div className="font-mono text-[11px] text-[var(--ink-3)]">complexity 31</div>
        </div>

        <div className="ak-ask absolute left-[6%] top-[12%] flex items-center gap-2 px-3 py-2 bg-[var(--surface)] border-[2.5px] border-[var(--line)] rounded-[var(--r-sm)] shadow-[var(--sh-sm)]">
          <kbd className="font-mono text-[11px] font-bold px-1.5 py-0.5 border-2 border-[var(--line)] rounded">
            Ctrl K
          </kbd>
          <span className="ak-type font-mono text-xs font-bold">split reading from parsing</span>
        </div>

        <svg
          className="ak-arrow absolute inset-0 w-full h-full"
          viewBox="0 0 600 300"
          preserveAspectRatio="none"
          fill="none"
        >
          <title>Arrow from the function to the proposed one</title>
          <path
            d="M200 135 C 270 135, 290 90, 360 90"
            stroke="var(--ok)"
            strokeWidth="3"
            strokeDasharray="7 6"
          />
          <path d="M352 82 L364 90 L352 98" stroke="var(--ok)" strokeWidth="3" />
        </svg>

        <div className="ak-new absolute right-[7%] top-[16%] px-4 py-3 bg-[var(--surface)] border-[2.5px] border-dashed border-[var(--ok)] rounded-[var(--r-sm)]">
          <div className="font-mono text-sm font-bold text-[var(--ok)]">+ read_file()</div>
          <div className="font-mono text-[11px] text-[var(--ink-3)]">proposed</div>
        </div>

        <div className="ak-old absolute right-[7%] bottom-[16%] px-4 py-3 bg-[var(--surface)] border-[2.5px] border-dashed border-[var(--danger)] rounded-[var(--r-sm)]">
          <div className="font-mono text-sm font-bold line-through text-[var(--danger)]">
            parse_inline()
          </div>
          <div className="font-mono text-[11px] text-[var(--ink-3)]">would be removed</div>
        </div>
      </div>
    </div>
  );
}
