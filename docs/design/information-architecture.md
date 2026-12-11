# Information architecture (2026-12-08)

Each idea has one home. A tab does one job, and a button that does the same job in two
places is removed.

## Tabs

| Tab | Job | Not here |
| --- | --- | --- |
| **Diagrams** (was System) | A gallery of whole-project diagrams to read and download: System, Flow, Memory, at Simple, Standard or Deep detail. Later: Git history. | Step-by-step runs. "Walk through in Code map" sends a run to Code map. |
| **Code map** | The one home of workflows: zoom from tiers to one function, the guided walkthrough of an example run, and the Workflow (clean path) panel. | Whole-project diagrams. |
| **Packages** | Workspace packages (monorepos only). | |
| **UI map** | The screens and the elements on them, and what each element calls. | Example runs play in Code map. |
| **Data** | The ER diagram: tables, keys, links, views, triggers. | |
| **Concepts** (was How it works / Code insights) | The ideas the code uses: AI pipeline, data structures, memory and caching, libraries. Every finding links to its function in Code map. | Workflows. |
| **Live** | Only the project's own processes while it runs. | Facts about this computer. |

## Out of the tab bar

- **Know your computer** (was the Your computer tab): CPU, memory, OS and "will a model
  fit". Opened from the Settings menu (gear icon). Not a tab, not in Live.
- **Settings menu**: Local AI models, Know your computer, Check for updates.

## Removed duplicates

- Top-bar **Workflow** button: removed. Workflow is a toggle in the Code map zoom bar, and
  the Inspector's "Show workflow" button stays (it opens the same panel in Code map).
- **DSA tools** drawer: removed. Its four parts (in your code, hidden inside tools,
  real-life problems, slow spots) are now the sections of Concepts > Data structures.
- Concepts > Memory and caching: the model-size calculator moved to Know your computer.
  That tab shows the project's own memory and cache (built in another thread).

## Routing (shared by all threads)

- View keys in `store.ts` do not change (`system`, `architecture`, `insights`, `about`);
  only the labels do. This keeps parallel work mergeable.
- `playRun(runId)` sets `view: "architecture"` and `walkthroughRun: runId`. The Code map
  walkthrough reads `walkthroughRun` and clears it. Until it lands, Code map reveals the
  run's first step.
- `reveal(id)` stays the one way to jump to anything: data models open in Data, UI
  elements in UI map, everything else in Code map.
- The Workflow panel only shows on Code map; leaving Code map closes it.

## Storage (view key `storage`)

- The one home for non-code files: media, documents, archives, datasets, models. They get a
  size and a place, never a code map. The Code map and Diagrams do not list them.
- The Storage tier card on the Code map shows the biggest asset kinds and links here.
- A folder with no code opens on Storage. The survey lives in the store (`survey`) so the tab
  and the tier card share one walk.
