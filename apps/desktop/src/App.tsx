import { AnimatePresence, motion } from "motion/react";
import { AboutSystem } from "./components/AboutSystem";
import { Analyzing } from "./components/Analyzing";
import { Connect } from "./components/Connect";
import { DataErView } from "./components/er/ErView";
import { GitBar } from "./components/git/GitBar";
import { GitPanel } from "./components/git/GitPanel";
import { Inspector } from "./components/Inspector";
import { InsightsView } from "./components/insights/InsightsView";
import { WorkflowDrawer } from "./components/insights/Workflow";
import { LiveView } from "./components/live/LiveView";
import { PackagesView } from "./components/PackagesView";
import { Palette } from "./components/Palette";
import { Lens, PortalScene } from "./components/Portal";
import { Setup } from "./components/Setup";
import { Sidebar } from "./components/Sidebar";
import { StorageView } from "./components/StorageView";
import { SystemView } from "./components/system/SystemView";
import { TopBar } from "./components/TopBar";
import { AskComposer } from "./components/tools/AskComposer";
import { HealthDrawer } from "./components/tools/HealthDrawer";
import { IntegrityDrawer } from "./components/tools/IntegrityDrawer";
import { ProposalsDrawer } from "./components/tools/ProposalsDrawer";
import { UiMap } from "./components/UiMap";
import { UpdatePopup } from "./components/UpdatePopup";
import { ArchitectureView } from "./components/Views";
import { Welcome } from "./components/Welcome";
import { useStore } from "./store";

function Workspace() {
  const view = useStore((s) => s.view);
  const walking = useStore((s) => s.walking);
  const gitMode = useStore((s) => s.gitMode);
  return (
    <div className="ak-shell">
      <TopBar />
      {gitMode && <GitBar />}
      <div className="ak-body">
        {gitMode && <GitPanel />}
        {view !== "insights" &&
          view !== "live" &&
          view !== "about" &&
          view !== "system" &&
          view !== "er" &&
          view !== "packages" &&
          view !== "storage" &&
          !gitMode &&
          !walking && <Sidebar />}
        <main className="ak-main">
          <PortalScene sceneKey={view}>
            {view === "system" && <SystemView />}
            {view === "architecture" && <ArchitectureView />}
            {view === "packages" && <PackagesView />}
            {view === "storage" && <StorageView />}
            {view === "er" && <DataErView />}
            {view === "ui" && <UiMap />}
            {view === "insights" && <InsightsView />}
            {view === "live" && <LiveView />}
            {view === "about" && <AboutSystem />}
          </PortalScene>
          <Lens />
          {view === "architecture" && <WorkflowDrawer />}
          <HealthDrawer />
          <IntegrityDrawer />
          <ProposalsDrawer />
          <AskComposer />
        </main>
        {view !== "live" &&
          view !== "insights" &&
          view !== "about" &&
          view !== "system" &&
          view !== "er" &&
          view !== "packages" &&
          view !== "storage" &&
          !walking && <Inspector />}
      </div>
      <Palette />
    </div>
  );
}

export default function App() {
  const phase = useStore((s) => s.phase);
  const error = useStore((s) => s.error);
  const reset = useStore((s) => s.reset);
  return (
    <>
      <UpdatePopup />
      <AnimatePresence mode="wait">
        <motion.div
          key={phase}
          className="h-full w-full"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.35 }}
        >
          {phase === "welcome" && <Welcome />}
          <Setup />
          <Connect />
          {phase === "analyzing" && <Analyzing />}
          {phase === "ready" && <Workspace />}
          {phase === "error" && (
            <div className="ak-welcome">
              <div className="relative z-10 max-w-lg text-center">
                <div className="text-lg font-semibold">Analysis failed</div>
                <div className="ak-muted ak-mono mt-2 text-sm break-all">{error}</div>
                <div className="mt-4 flex justify-center gap-2">
                  <button type="button" className="ak-btn" onClick={reset}>
                    Back
                  </button>
                </div>
              </div>
            </div>
          )}
        </motion.div>
      </AnimatePresence>
    </>
  );
}
