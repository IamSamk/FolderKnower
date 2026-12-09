import {
  Award,
  Clock,
  Command,
  FileDown,
  Footprints,
  Ghost,
  Monitor,
  Table2,
  Target,
} from "lucide-react";
import { ProposalDemo } from "./ProposalDemo";
import { Showcase } from "./Showcase";

const NEW = [
  {
    icon: Award,
    title: "Grade badge",
    desc: "A to D and a score out of 100, always in the top bar.",
  },
  {
    icon: Command,
    title: "Visual IDE",
    desc: "Press Ctrl+K on a box to ask. Proposals show as green and red boxes.",
  },
  {
    icon: Ghost,
    title: "Ghost boxes",
    desc: "See new calls and removed functions before any file changes.",
  },
  {
    icon: Target,
    title: "Expectations",
    desc: "Write rules such as “the UI never imports the database”. The grade checks them.",
  },
  {
    icon: Clock,
    title: "Git history",
    desc: "Scrub through commits. Each one gets its own score.",
  },
  {
    icon: Monitor,
    title: "Live UI previews",
    desc: "Real pictures of your running screens, linked to the code that draws them.",
  },
  { icon: Table2, title: "ER diagrams", desc: "Hundreds of tables, grouped by how they link." },
  { icon: FileDown, title: "Diagram export", desc: "Save any diagram as PNG or Mermaid." },
  {
    icon: Footprints,
    title: "Guided walkthrough",
    desc: "Play a click all the way to the database, one step at a time.",
  },
];

export function WhatsNew() {
  return (
    <section
      id="whats-new"
      className="scroll-mt-16 py-24 border-t-[2.5px] border-[var(--line)] bg-[var(--surface-2)]"
    >
      <div className="max-w-6xl mx-auto px-6">
        <div className="max-w-2xl mb-12">
          <p className="ak-eyebrow mb-3">New in 0.14 and 0.15</p>
          <h2 className="text-3xl sm:text-4xl font-extrabold tracking-tight text-[var(--ink)]">
            Read the code. Grade it. Plan changes on the map.
          </h2>
          <p className="text-[var(--ink-2)] text-base font-medium mt-3">
            These screenshots come from the app reading its own source.
          </p>
        </div>

        <Showcase />

        <div className="mt-20 grid grid-cols-1 lg:grid-cols-12 gap-8 items-center">
          <div className="lg:col-span-5">
            <h3 className="text-2xl font-extrabold tracking-tight text-[var(--ink)] mb-3">
              Ask on the map. Check before you change.
            </h3>
            <p className="text-[var(--ink-2)] font-medium leading-relaxed">
              A proposal never edits your files. It shows what it would add, what it would remove,
              which callers are at risk and what the grade would be. You accept or reject it.
            </p>
          </div>
          <div className="lg:col-span-7">
            <ProposalDemo />
          </div>
        </div>

        <ul className="mt-20 grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-6">
          {NEW.map(({ icon: Icon, title, desc }) => (
            <li key={title} className="ak-card p-5 flex items-start gap-4">
              <Icon size={22} strokeWidth={2.5} className="text-[var(--accent)] shrink-0 mt-0.5" />
              <div>
                <h4 className="font-extrabold text-[var(--ink)]">{title}</h4>
                <p className="text-sm text-[var(--ink-2)] font-medium mt-1 leading-relaxed">
                  {desc}
                </p>
              </div>
            </li>
          ))}
        </ul>

        <p className="mt-10">
          <a href="#download" className="ak-btn ak-btn-accent">
            Download the latest version
          </a>
        </p>
      </div>
    </section>
  );
}
