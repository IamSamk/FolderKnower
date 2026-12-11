import {
  Activity,
  Boxes,
  Brain,
  Check,
  ClipboardCopy,
  Container,
  Database,
  Download,
  GitBranch,
  GitPullRequestArrow,
  HardDrive,
  Laptop,
  Moon,
  MousePointer2,
  Network,
  Package,
  PencilLine,
  Plug,
  RefreshCw,
  Route,
  Search,
  Settings,
  Sparkles,
  Sun,
  TriangleAlert,
  Volume2,
  X,
} from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { copyDigest, exportJson, isTauri } from "../lib/backend";
import { GRADE_COLOR } from "../lib/integrity";
import { appProfile } from "../lib/profile";
import { canPropose } from "../lib/proposals";
import { play, useSound } from "../lib/sound";
import { TIER_COLOR } from "../lib/theme";
import { type ThemePref, useTheme } from "../lib/themeMode";
import { type Focus, useStore, type View } from "../store";
import { LegendButton } from "./Legend";
import { originOf } from "./Portal";
import { useProposals } from "./tools/ProposalsDrawer";
import { requestUpdateCheck } from "./UpdatePopup";

function crumb(f: Focus, label: (id: string) => string): { text: string; color?: string } {
  switch (f.level) {
    case "system":
      return { text: "Whole app" };
    case "tier":
      return { text: f.tier, color: TIER_COLOR[f.tier] };
    case "cluster":
      return { text: f.clusterId.split(":").pop() ?? f.clusterId };
    case "file":
      return { text: label(f.fileId) };
    case "function":
      return { text: `${label(f.fnId)}()` };
  }
}

const LEVEL_NAMES = ["System tiers", "Subsystems", "Files", "Functions and calls", "One function"];

export function ThemeSwitch() {
  const pref = useTheme((s) => s.pref);
  const setPref = useTheme((s) => s.setPref);
  const opts: { k: ThemePref; icon: React.ReactNode; label: string }[] = [
    { k: "light", icon: <Sun size={14} strokeWidth={2.4} />, label: "Light" },
    { k: "system", icon: <Laptop size={14} strokeWidth={2.4} />, label: "Match system" },
    { k: "dark", icon: <Moon size={14} strokeWidth={2.4} />, label: "Dark" },
  ];
  return (
    <div className="ak-themesw" role="radiogroup" aria-label="Theme">
      {opts.map((o) => (
        <button
          key={o.k}
          type="button"
          role="radio"
          aria-checked={pref === o.k}
          title={o.label}
          className={pref === o.k ? "on" : ""}
          onClick={() => setPref(o.k)}
        >
          {pref === o.k && (
            <motion.span
              layoutId="themepill"
              className="ak-themesw-pill"
              transition={{ type: "spring", stiffness: 500, damping: 34 }}
            />
          )}
          <span className="relative">{o.icon}</span>
        </button>
      ))}
    </div>
  );
}

/** One gear for everything that is about the app or this computer, not the project. */
function SettingsMenu() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const go = useStore((s) => s.go);
  const sounds = useSound((s) => s.on);
  useEffect(() => {
    if (!open) return;
    const off = (e: PointerEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("pointerdown", off);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", off);
      window.removeEventListener("keydown", esc);
    };
  }, [open]);
  const items: { icon: React.ReactNode; label: string; hint: string; run: () => void }[] = [
    {
      icon: <Sparkles size={15} strokeWidth={2.4} />,
      label: "Local AI models",
      hint: "Pick, download or link the models that explain your code",
      run: () => useStore.setState({ setupOpen: true }),
    },
    {
      icon: <Plug size={15} strokeWidth={2.4} />,
      label: "Connect to your AI tool",
      hint: "Claude Desktop, Cursor, VS Code and more can read this project",
      run: () => useStore.setState({ connectOpen: true }),
    },
    {
      icon: <Laptop size={15} strokeWidth={2.4} />,
      label: "Know your computer",
      hint: "CPU, memory, and which models fit on this machine",
      run: () => {
        const r = ref.current?.getBoundingClientRect();
        go({ x: r?.x ?? 800, y: r?.y ?? 0 }, "tab", () => useStore.getState().setView("about"));
      },
    },
    {
      icon: <Volume2 size={15} strokeWidth={2.4} />,
      label: sounds ? "Sounds: on" : "Sounds: off",
      hint: "Soft cues when panels and tabs open",
      run: () => useSound.getState().setOn(!sounds),
    },
    {
      icon: <RefreshCw size={15} strokeWidth={2.4} />,
      label: "Check for updates",
      hint: "Look for a newer FolderKnower release",
      run: requestUpdateCheck,
    },
  ];
  return (
    <div className="ak-menu-wrap" ref={ref}>
      <button
        type="button"
        className={`ak-tool ${open ? "on" : ""}`}
        title="Settings"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <Settings size={15} strokeWidth={2.4} />
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            role="menu"
            className="ak-menu"
            initial={{ opacity: 0, y: -4 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.14 }}
          >
            {items.map((it) => (
              <button
                key={it.label}
                type="button"
                role="menuitem"
                onClick={() => {
                  setOpen(false);
                  it.run();
                }}
              >
                {it.icon}
                <span>
                  <b>{it.label}</b>
                  <span className="ak-muted">{it.hint}</span>
                </span>
              </button>
            ))}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export function TopBar() {
  const ix = useStore((s) => s.ix);
  const [copied, setCopied] = useState(false);
  const [saved, setSaved] = useState<"ok" | "err" | null>(null);
  const view = useStore((s) => s.view);
  const stack = useStore((s) => s.stack);
  const inspect = useStore((s) => s.inspect);
  const setInspect = useStore((s) => s.setInspect);
  const reset = useStore((s) => s.reset);
  const setPalette = useStore((s) => s.setPalette);
  const go = useStore((s) => s.go);
  const workflowOpen = useStore((s) => s.workflowOpen);
  const openWorkflow = useStore((s) => s.openWorkflow);
  const closeWorkflow = useStore((s) => s.closeWorkflow);
  const toggleHealth = useStore((s) => s.toggleHealth);
  const healthOpen = useStore((s) => s.healthOpen);
  const health = useStore((s) => s.ix?.g.health);
  const errors = health?.issues.filter((i) => i.severity === "error").length ?? 0;
  const rating = useStore((s) => s.ix?.g.integrity);
  const integrityOpen = useStore((s) => s.integrityOpen);
  const toggleIntegrity = useStore((s) => s.toggleIntegrity);
  const proposalsOpen = useStore((s) => s.proposalsOpen);
  const toggleProposals = useStore((s) => s.toggleProposals);
  const root = useStore((s) => s.root);
  const editing = useStore((s) => s.editing);
  const gitMode = useStore((s) => s.gitMode);
  const setGitMode = useStore((s) => s.setGitMode);
  const toggleEditing = useStore((s) => s.toggleEditing);
  const { list: proposals } = useProposals();
  if (!ix) return null;
  const top = stack[stack.length - 1];
  const profile = appProfile(ix);
  const views: { k: View; label: string; icon: React.ReactNode }[] = [
    { k: "system", label: "Diagrams", icon: <Container size={15} strokeWidth={2.4} /> },
    { k: "architecture", label: "Code map", icon: <Network size={15} strokeWidth={2.4} /> },
    ...((ix.g.insights?.packages?.length ?? 0) > 1
      ? [
          {
            k: "packages" as View,
            label: "Packages",
            icon: <Package size={15} strokeWidth={2.4} />,
          },
        ]
      : []),
    // A screen-less project (server only, library, CLI) has no UI map; a project with no tables
    // or models has no Data tab. The tab you are on always stays.
    ...(profile.hasUi || view === "ui"
      ? [{ k: "ui" as View, label: "UI map", icon: <Boxes size={15} strokeWidth={2.4} /> }]
      : []),
    ...(profile.hasData || view === "er"
      ? [{ k: "er" as View, label: "Data", icon: <Database size={15} strokeWidth={2.4} /> }]
      : []),
    {
      k: "insights",
      label: profile.insightsLabel,
      icon: <Brain size={15} strokeWidth={2.4} />,
    },
    { k: "storage", label: "Storage", icon: <HardDrive size={15} strokeWidth={2.4} /> },
    { k: "live", label: "Live", icon: <Activity size={15} strokeWidth={2.4} /> },
  ];
  const switchView = (k: View, el: Element) => {
    if (k === view) return;
    play("tab");
    go(originOf(el), "tab", () => useStore.getState().setView(k));
  };
  const back = (i: number) => {
    if (i === stack.length - 1) return;
    const main = document.querySelector(".ak-main")?.getBoundingClientRect();
    go({ x: (main?.width ?? 800) / 2, y: (main?.height ?? 600) / 2 }, "out", () =>
      useStore.setState({ stack: stack.slice(0, i + 1) }),
    );
  };
  return (
    <header className="ak-topbar">
      <button type="button" className="ak-brand" onClick={reset} title="Open another folder">
        <img src="/icon.png" alt="" />
        <span>{ix.g.repoName}</span>
      </button>
      <nav className="ak-tabs-main" aria-label="Views">
        {views.map((v) => (
          <button
            key={v.k}
            type="button"
            className={view === v.k ? "on" : ""}
            onClick={(e) => switchView(v.k, e.currentTarget)}
          >
            {view === v.k && (
              <motion.span
                layoutId="viewpill"
                className="ak-tabpill"
                transition={{ type: "spring", stiffness: 480, damping: 34 }}
              />
            )}
            <span className="relative flex items-center gap-1.5">
              {v.icon}
              {v.label}
            </span>
          </button>
        ))}
      </nav>
      {view === "architecture" && (
        <nav className="ak-crumbs" aria-label="Zoom path">
          {stack.map((f, i) => {
            const c = crumb(f, ix.label);
            return (
              <motion.button
                key={`${i}-${c.text}`}
                type="button"
                initial={{ opacity: 0, y: -6 }}
                animate={{ opacity: 1, y: 0 }}
                className={`ak-crumb ${i === stack.length - 1 ? "on" : ""}`}
                onClick={() => back(i)}
                style={c.color ? ({ "--c": c.color } as React.CSSProperties) : undefined}
              >
                {c.text}
              </motion.button>
            );
          })}
          <span className="ak-level" title="Zoom level">
            {LEVEL_NAMES[stack.length - 1]}
          </span>
          <button
            type="button"
            className={`ak-tool ak-tool-label ${workflowOpen ? "on" : ""}`}
            title="Workflow: the clean path through the code at this zoom level"
            aria-pressed={workflowOpen}
            onClick={() =>
              workflowOpen
                ? closeWorkflow()
                : openWorkflow(top.level === "function" ? top.fnId : null)
            }
          >
            <Route size={15} strokeWidth={2.4} />
            Workflow
          </button>
        </nav>
      )}
      <div className="ml-auto flex items-center gap-2">
        {rating && (
          <button
            type="button"
            className={`ak-tool ak-tool-label ${integrityOpen ? "on" : ""}`}
            aria-pressed={integrityOpen}
            onClick={toggleIntegrity}
            title={`Integrity ${rating.score}/100: correctness, complexity, size, modularity and tests`}
          >
            <span
              className="ak-grade"
              style={{ "--g": GRADE_COLOR[rating.grade] } as React.CSSProperties}
            >
              {rating.grade}
            </span>
            {rating.score}
          </button>
        )}
        {canPropose(root) && (
          <button
            type="button"
            className={`ak-tool ak-tool-label ${gitMode ? "on" : ""}`}
            aria-pressed={gitMode}
            onClick={() => setGitMode(!gitMode)}
            title="Git mode: see how the project changed, commit by commit"
          >
            <GitBranch size={15} strokeWidth={2.4} />
            Git
          </button>
        )}
        {canPropose(root) && view === "architecture" && (
          <button
            type="button"
            className={`ak-tool ak-tool-label ${editing ? "on" : ""}`}
            aria-pressed={editing}
            onClick={toggleEditing}
            title="Edit mode: select a box, press Ctrl K and say what should change there"
          >
            <PencilLine size={15} strokeWidth={2.4} />
            Edit
          </button>
        )}
        {canPropose(root) && (
          <button
            type="button"
            className={`ak-tool ak-tool-label ${proposalsOpen ? "on" : ""}`}
            aria-pressed={proposalsOpen}
            onClick={toggleProposals}
            title="Changes your AI agent proposed through fknow mcp"
          >
            <GitPullRequestArrow size={15} strokeWidth={2.4} />
            {proposals.length > 0 ? proposals.length : ""}
          </button>
        )}
        {health && (
          <button
            type="button"
            className={`ak-tool ak-tool-label ak-problems ${errors ? "err" : "warn"} ${healthOpen ? "on" : ""}`}
            aria-pressed={healthOpen}
            onClick={toggleHealth}
            title="Problems found without running the code: syntax errors, missing files and packages, dead routes"
          >
            <TriangleAlert size={15} strokeWidth={2.4} />
            {health.issues.length} problem{health.issues.length === 1 ? "" : "s"}
          </button>
        )}
        <button
          type="button"
          className="ak-tool"
          onClick={() => setPalette(true)}
          title="Jump to anything (Ctrl K)"
        >
          <Search size={15} strokeWidth={2.4} />
          <kbd>Ctrl K</kbd>
        </button>
        <button
          type="button"
          className={`ak-tool ${inspect ? "on" : ""}`}
          title="Pointer: pick a UI element and follow it"
          aria-pressed={inspect}
          onClick={(e) => {
            setInspect(!inspect);
            if (!inspect && view !== "ui") switchView("ui", e.currentTarget);
          }}
        >
          <MousePointer2 size={15} strokeWidth={2.4} />
        </button>
        <LegendButton />
        <SettingsMenu />
        {isTauri && (
          <button
            type="button"
            className="ak-tool"
            title={copied ? "Copied" : "Copy a Markdown summary with diagrams"}
            onClick={() =>
              void copyDigest(ix.g).then((ok) => {
                if (!ok) return;
                setCopied(true);
                window.setTimeout(() => setCopied(false), 1500);
              })
            }
          >
            {copied ? (
              <Check size={15} strokeWidth={2.4} />
            ) : (
              <ClipboardCopy size={15} strokeWidth={2.4} />
            )}
          </button>
        )}
        <button
          type="button"
          className="ak-tool"
          title={
            saved === "ok"
              ? "Saved"
              : saved === "err"
                ? "Could not save the file"
                : "Download architecture.json"
          }
          onClick={() => {
            exportJson(ix.g)
              .then((path) => path && setSaved("ok"))
              .catch(() => setSaved("err"))
              .finally(() => window.setTimeout(() => setSaved(null), 2000));
          }}
        >
          {saved === "ok" ? (
            <Check size={15} strokeWidth={2.4} />
          ) : saved === "err" ? (
            <X size={15} strokeWidth={2.4} />
          ) : (
            <Download size={15} strokeWidth={2.4} />
          )}
        </button>
        <ThemeSwitch />
      </div>
    </header>
  );
}
