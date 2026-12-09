# M13: visual IDE, integrity rating, proposed changes

Code map becomes the place where you change code, not only read it. You point at a box,
press Ctrl+K, say what you want, and the change comes back as boxes: green for added,
red for removed, amber for changed. Nothing is written to disk until you accept it.
The same green/red picture shows a Git commit, an AI agent's proposal, or a branch.

Every number here is deterministic. A model may write a proposal; it never scores one.

## Phases

- [x] **Phase 1: integrity rating**
  - [x] `ark_core::integrity::rate(&graph)`: 0-100 score, A-E grade, five dimensions
  - [x] Each dimension lists its worst offenders with `path:line`, the measured value and a fix
  - [x] Hotspot files: the files that cost the most points, so you know where to start
  - [x] `fknow integrity <path>` (text or `--json`), exit 1 below a `--min` score for CI
  - [x] Rating shipped on the graph (`integrity` in architecture.json), so the app, the
        CLI and the MCP server show the same number
  - [x] Desktop: grade badge in the top bar, a drawer with the five bars, offenders and
        hotspots; clicking one opens its box in Code map (existing `reveal(id)`)
  - [x] Code map: red rim and a word (`complex`, `long`, `tangled`, `broken`) on boxes
        among the worst offenders
- [x] **Phase 2: proposed-changes MCP server + agent skill**
  - [x] `fknow mcp <repo>`: MCP server over stdio, speaks 2026-07-28 (`server/discover`,
        stateless) and still answers 2025-11-25 clients (`initialize`, `ping`)
  - [x] Read tools: `overview`, `find`, `impact`, `integrity`, `check`
  - [x] `propose_change`: the agent sends whole-file contents or exact-once replacements;
        the server re-parses before and after and returns added / removed / changed
        functions, the callers each change can break, and the integrity delta
  - [x] Proposals saved to `.fknow/proposals/<id>.json`; source files are never written
  - [x] `list_proposals`, `get_proposal`
  - [x] `docs/integrations/agent-skill/SKILL.md`: when an agent should call which tool
  - [x] Setup snippets for Claude Code, Cursor, VS Code, Windsurf, Zed
  - [x] Desktop: Proposals inbox; accept writes the files (refused if any changed since
        the proposal, by blake3 hash) and re-reads the folder, reject deletes the proposal
  - [x] Eye button marks the proposal's functions on the Code map: green added, red dashed
        removed, amber changed (first slice of Phase 3)
- [ ] **Phase 3: visual diff renderer** (shared by proposals, commits and branches)
  - [ ] One `GraphDiff` type: functions and files added / removed / changed, edges added /
        removed, integrity before / after
  - [x] Code map overlay: green fill for added boxes, red dashed ghost boxes for removed
        ones kept in place, amber rim for changed, new arrows drawn in green
        (done: green boxes for added functions in the file view, red / amber rims)
  - [x] Side panel: per-box before/after code, the callers at risk, the score change
        (in the proposal card: click a function for its line diff)
  - [ ] Walkthrough thread hook: a proposal plays as a walkthrough over the new arrows
- [ ] **Phase 4: Ctrl+K on a node (visual IDE mode)**
  - [x] Toggle "Edit" in Code map; Ctrl+K on a box opens a prompt anchored to that box
  - [x] The prompt carries the box's code, its callers and callees, the rules and the
        integrity offenders nearby (grounded context, nothing else)
        (`ark_core::request`, `.fknow/requests/<id>.json`, MCP `list_requests`)
  - [ ] Local model (llama.cpp) or the user's own agent through MCP writes the proposal
  - [x] The result renders through Phase 3; Accept / Reject / Refine (a refine request
        names the proposal; the answer replaces it)
  - [x] "Where would this go?": before writing code, suggest the box a feature belongs in,
        ranked by rare shared words in paths, folders and function names
        (`ark_core::place`, `fknow where`, MCP `where_would_this_go`, Ctrl+K with nothing
        selected in Edit mode; the best spot pulses)
- [x] **Phase 5: visualizing expectations**
  - [x] An expectation is a checkable sentence about the graph: "Save reaches the todos
        table", "the frontend never imports the database client", "search stays O(N log N)"
  - [x] Stored in `.fknow/expectations.json`, checked on every scan and on every proposal
        (`ark_core::expect`: reaches, neverImports, maxComplexity; `fknow expect`)
  - [x] Pass/fail overlay: the path that proves it in green, the hop that breaks it in red
        (Integrity drawer > Expectations; click draws the path)
  - [x] MCP tool `check_expectation`, so an agent can test its own change before proposing
  - [x] Integrity rating gains an "expectations met" dimension once any exist
- [ ] **Phase 6: Git history in Diagrams**
  - [x] Timeline strip under the Diagrams tab: commits from `git log` (no network)
  - [x] Pick a commit: its tree is analyzed from `git archive` into a temp dir, cached by
        tree hash, and diffed against the current graph through Phase 3
        (`ark_core::history`: private index + `checkout-index` into the cache dir;
        `GraphDiff`; `fknow history --at`; every tab shows that version until "Back to now")
  - [x] Integrity score per commit: known scores stand as bars on the timeline, Score
        fills in the rest newest first (`history::known_scores` / `score_at`, cached as
        `<tree>.score.json`; `fknow history` shows known grades)
  - [ ] Scrub the timeline to watch the architecture grow
  - [x] Download any version's diagrams (the Diagrams tab export, per revision)

## Integrity rating

Five dimensions, each a share of the code that passes a fixed rule, so every point can be
traced to a line.

| Dimension   | Weight | Passes when                                                     |
| ----------- | -----: | --------------------------------------------------------------- |
| Correctness |     30 | the file has no error-level problem (`fknow check`); warnings cost half |
| Complexity  |     25 | the function has cyclomatic <= 10, cognitive <= 15, nesting <= 4 |
| Size        |     15 | the function is <= 60 lines and its file is <= 600 lines          |
| Modularity  |     15 | the file is in no import cycle and imports <= 20 files            |
| Tests       |     15 | a test file imports the source file                               |

Grade: A >= 90, B >= 80, C >= 70, D >= 55, E below. Thresholds follow the usual
industry cut-offs (McCabe 10, SonarSource cognitive 15, CodeScene's "brain method" and
low-cohesion smells). Score = weighted mean of the five shares, rounded.

Not yet: churn-weighted hotspots (needs Git history, Phase 6), duplicated code, dead code
(name-matched calls are too loose to call a function unused).

## MCP server

`fknow mcp /path/to/repo` reads JSON-RPC lines on stdin and writes them on stdout.
The graph is built once at start and rebuilt when a proposal is checked.

| Tool             | What it returns                                                    |
| ---------------- | ------------------------------------------------------------------ |
| `overview`       | headline, tiers, features, routes, data models, integrity grade   |
| `find`           | functions and files matching a name, with `path:line`              |
| `impact`         | callers and callees of a function, two hops, with the files        |
| `integrity`      | the full rating                                                    |
| `check`          | problems found without running anything                           |
| `propose_change` | the parsed effect of the edit, saved as a proposal                 |
| `list_proposals` | saved proposals, newest first                                      |
| `get_proposal`   | one proposal in full                                               |
| `list_requests`  | open Ctrl+K change requests with their grounded context            |
| `expectations`   | saved expectations, each passed or failed with its path            |
| `check_expectation` | one ad hoc expectation                                          |

Rules: the server never writes source files, never runs project code and never opens a
network socket. Paths outside the repository are refused.

## Hooks for other threads

- Code map walkthrough: Phase 3 exposes `GraphDiff` and a list of new edges in call order,
  so the walkthrough can play a proposal without its own diff logic.
- Navigation: integrity offenders and proposal boxes carry node ids already used by Code
  map (`fn:` and `file:` ids); the panel only calls the existing focus hook.
