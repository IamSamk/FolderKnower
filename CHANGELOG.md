# Changelog

Notes for each version are shown in the in-app update pop-up and on the website's releases page.

## [Unreleased]

## [0.16.1] - 2026-12-11

- Connect to your AI tool is more forgiving and tells you if it worked: config files with a byte-order mark, comments or trailing commas are read (the old copy is kept as `.bak`); Claude Desktop from the Microsoft Store is found and written too; and the dialog shows **Connected: Cursor, last seen 2 min ago** once the tool has used the project.

- Git mode: a **Changes** list for the picked commit or compare. Each changed file and function is a row. Click one and the Code map flies to its box and lights it up. Previous and next buttons step through the list.
- Reading Git no longer flashes console windows on Windows. Every child process starts hidden. A calm progress bar with a percentage and a Cancel button shows while a commit is compared or rated.
- Diagram PNG and SVG export: arrowheads are solid and edge colours are written plainly, so arrows stay thin and clear.

## [0.16.0] - 2026-12-11

- Git mode (top bar, **Git**): the app turns green and shows how the project changed, from its own `.git`. Pick any commit, or compare two. Code map boxes are marked added (green), changed (amber) or removed (red, struck, drawn where the code was), down to single functions, with file counts on tier and subsystem boxes. Branch and tag picker, stable versions marked (release tag, branch tip, or a steady A or B grade), a legend, and a box to type the remote address when `.git` has none. Cherry-pick shows what it changes, asks, then lands on a new branch in a separate worktree so your branch and open files stay untouched. Replaces the History strip. `fknow git` does the same in a terminal. See `docs/git-mode.md`.
- Storage tab: any folder sorted like a file explorer (WinDirStat, `tree`). A size map you open folder by folder, a kind bar and legend (video, images, PDFs and office files, archives, programs, fonts, AI models, datasets, databases, 3D and design, disk images), the file types with what FolderKnower does with each, and the largest files. Videos, PDFs and the like get a size, not a code map. A folder with no code opens on it, and the Storage tier on the Code map lists the biggest asset kinds. `fknow storage <folder>` prints the same in a terminal.
- `docs/file-types.md` lists every file type: parsed with a code map, read as text, counted but not parsed yet, or only detected. A test keeps it in step with the code.
- Connect to your AI tool: Settings, **Connect to your AI tool** writes the FolderKnower MCP entry into Claude Desktop, Cursor, VS Code, Claude Code or Windsurf (Zed: copy and paste), after showing exactly what it will write. Your other servers are kept and the old file is saved as `.bak`. Cursor and VS Code also get a one-click install link. The same from a terminal: `fknow connect <tool>`.
- `npx -y fknow ...` works: the new `fknow` npm package downloads the matching prebuilt binary from the release, checks its SHA-256, and runs it, so MCP configs and CI need no Rust and no manual install.

## [0.15.1] - 2026-12-11

- Fixed a crash that stopped the analysis on SQL files with arrow or accented characters in comments, which also left the app unable to analyse anything else afterwards. A problem file now only skips itself.
- Cancel an analysis: press Esc or the Cancel button on the Analyzing screen. It really stops the scan and takes you back to the start.
- Analyzing now shows time elapsed and an estimate of the time left, plus how many files are done.
- Huge folders are safe: installed packages and environments (site-packages, conda pkgs and envs, caches) are skipped, a whole drive skips the operating system's folders, and a scan stops at 40,000 files with a note in the sidebar saying the picture is partial.

## [0.15.0] - 2026-12-09

- Integrity over time: on the History timeline, every commit whose version you have opened shows as a bar as tall as its integrity score, coloured by grade, and hovering shows the grade. **Score** rates the rest, newest first, one version at a time; press again to stop. Each version is analysed once. `fknow history` lists the known grades too.

- Refine a proposal: the Refine button in the Proposals drawer opens the Ctrl K box on the change's function. Say what should be different; your agent's answer replaces the old proposal.
- Where would this go? In Edit mode on the Code map, press Ctrl K with nothing selected and describe a feature. FolderKnower lists the files it most likely belongs in, with the nearest function and the words that matched; pick one to ask for the change right there. Also `fknow where` and the MCP tool `where_would_this_go`.

- Integrity gains an Expectations rule (weight 15) when your project has `.fknow/expectations.json`: the share of your sentences that hold. Without expectations the score is unchanged.
- Proposals: click a function in a proposal to see its code before and after, with added lines in green and removed lines in red.
- Git history in Diagrams: the History button opens a timeline of commits. Pick one to see the app as it was at that commit, in every tab (and download its diagrams); a banner says what changed since (files and functions added, removed, changed) and the integrity score then and now. "Back to now" returns. Read from Git on your computer only; your files are never touched. Each version is analysed once and cached.
- `fknow history <repo>` lists commits; `--at <commit>` shows what changed since then.
- Expectations: write sentences your code must keep true in `.fknow/expectations.json` (a call path exists, one folder never imports another, a folder stays under a complexity limit). The Integrity drawer lists each as pass or fail with why; click one to draw its path on the Code map, green where it holds and red where it breaks. Proposals show which expectations a change breaks. `fknow expect` checks them in CI; your agent can use the `expectations` and `check_expectation` tools.
- `.fknow/` now ignores only proposals and requests, so expectations can be committed.
- Visual IDE mode: turn on **Edit** in Code map, select a box and press Ctrl K to say what should change there. The ask is saved with the box's code, callers, callees and problems, so your own agent (through `fknow mcp`, tool `list_requests`) or any AI (Copy brief) writes the change from facts. The answer comes back as a proposal; waiting asks show in the Proposals drawer.
- Previewing a proposal draws its new functions as green boxes in the Code map file view; clicking a new function opens its file. Calls the change adds are drawn as green arrows, and functions it removes stay in place as struck-out red ghost boxes.
- Integrity grade in the top bar: click it for the five rules as bars, the worst functions and files per rule, and where to start. Clicking a row opens that box in Code map, and the worst boxes carry a red rim with a word saying why (complex, long, tangled, broken).
- Proposals inbox: changes your AI agent proposed through `fknow mcp` appear in the top bar. Each shows functions added, removed and changed, callers it may break and the score change. Accept writes the files (refused if any file changed since) and re-reads the folder; Reject deletes it; the eye button marks its boxes on the Code map.
- The Problems drawer shows again (its styles had been removed).

- Diagrams: a Download button saves the System, Flow or Memory diagram as a PNG image or SVG vector, at its full size.
- Data tab: Django signals (`@receiver`, `.connect`) and SQLAlchemy events (`listens_for`, `listen`) show up as triggers on their model, with timing, events, what the handler reads and writes, and whether it can reject the change.
- UI map shows the real thing: when a frontend that runs in a browser is found (Vite, Next.js, Remix, SvelteKit, Nuxt, Astro, Angular, CRA, Gradio, Streamlit, plain HTML), a Live bar offers to start it (you confirm the exact command) or capture a page already running. Each button, field and link is cropped tightly from the rendered page and replaces its sketch, linked to its source line (React 19 dev stacks and source maps, React 18, Vue and Svelte dev info, else the label).
- Ctrl-click a part in the UI map to open its page in an inspect window: hover shows tag, size in px and `file:line`; click jumps to its handler in Code map. The page gets no app permissions.
- Code map peeks show the captured crop when there is one.
- `fknow preview <repo>` lists viewable frontends; `--url http://localhost:5173` crops a running one into JSON. Uses Chrome, Edge, Chromium or Brave already on the computer (`FOLDERKNOWER_BROWSER` to pick one); only localhost pages open.

- Navigation: each idea has one home. "System" is now **Diagrams** (diagrams to read and download), "How it works" is now **Concepts**. Example runs play in **Code map** ("Walk through in Code map").
- The Workflow button moved from the top bar into the Code map zoom bar; the Workflow panel only shows in Code map.
- The DSA tools drawer is gone: its parts (in your code, hidden inside tools, real-life problems, slow spots) are now sections of Concepts > Data structures. Every data-structure card has an "Open in Code map" button.
- The "Your computer" tab is now **Know your computer** in the new Settings menu (gear), together with Local AI models and Check for updates.
- The model-size calculator left Concepts > Memory and caching; it lives in Know your computer.
- Download (architecture.json) works in the desktop app again: the save dialog was not allowed.

- Integrity rating: `fknow integrity` gives a 0-100 score and an A-E grade over correctness, complexity, size, modularity and tests. Every lost point names a `path:line` and a fix, and the worst files are listed first. `--min 70` fails CI below 70.
- MCP server for IDEs and AI agents: `fknow mcp <repo>` (MCP 2026-07-28, still answers 2025-11-25 clients). Tools: overview, find, impact, integrity, check, propose_change, list_proposals, get_proposal. A proposal is parsed into added, removed and changed functions with the callers it may break and the score change; it is saved under `.fknow/proposals/` and never written to your files.
- Agent skill for the MCP server: `docs/integrations/agent-skill/SKILL.md`.
- `.fknow/` folders are ignored by the scanner.

- Explain answers show how they were made: a scorecard (sentences checked against the graph, what was removed and why, average certainty, tokens/s), a certainty bar per sentence from token probabilities, and a check per sentence that lists any code name the facts do not contain or any call no edge shows.
- "How this answer was made" trace: every look, who chose it (the app, Laya or the narrator), how sure it was, and how many facts it added.
- New looks for the local model: which web routes reach a handler, which screen elements trigger it, and a name search seeded from the question.
- When Laya is installed it chooses the looks, with calibrated odds.
- A rolling tally of how the local model has done over the last 50 answers.
- Model calls turn off llama.cpp prompt-cache reuse so the same facts give the same answer.
- Data tab is now a full ER diagram: crow's-foot ends (one, zero or one, one or more, zero or more), lines from each foreign key column to the key it points at, `ON DELETE` actions, unique and nullable columns.
- Big schemas open as a map of groups (found from how tables link and share name prefixes). Click a group to open it. Search a table or column with `/`; double-click a table (or press `F`) to see only what touches it, 1 to 3 hops out.
- Views, triggers, stored procedures and functions are read from SQL files and migrations. Each one says what fires it, which tables it reads and writes, and whether it can reject a change.
- SQL migrations are applied in order: `ALTER TABLE ... ADD COLUMN / FOREIGN KEY`, `DROP TABLE` and unique indexes. Drizzle tables are read too.
- New "database app" example: a 34-table shop with views, triggers and procedures.
- System view can be panned (scroll or drag) and zoomed (Ctrl + scroll, pinch, or the +/- buttons) on every OS; it also re-measures after switching back from Flow or Memory.
- "Will a model fit on this computer?" moved out of Live into a new "Your computer" tab; Live only follows your project's own processes.
- The tab after Data adapts to the app: "How the AI works" when an AI system is found, "Code insights" otherwise, with a bar naming the app kind. UI map and Data tabs hide when there is no screen or no data model.
- The feature picker says it applies to System, Flow and Memory.
- Data structures: JS/TS `Map`/`Set` and `get`/`set`/`has` usage, library sorts, and a stack or queue used from several functions is one finding instead of duplicates.
- Scala is parsed (objects, traits, classes, defs, imports, calls).
- Maven, Gradle, sbt and .NET modules appear as workspace packages.
- Headline skips dev, example and test containers; repos that ship binaries list their programs (Go `cmd/`, Rust bins); library monorepos say so.
- AI agent and editor config folders (such as `.cursor/`) are ignored.

- Java and C# are parsed: classes, methods, imports, calls, Spring `@GetMapping` and ASP.NET `[HttpGet]` routes.

- Meilisearch-style `#[routes::routes(...)]` route macros and `sub(..)` mounts are read and composed.
- tRPC procedures appear as routes.
- Data-model export lists tables first and counts tables and schemas separately.

- Next.js `pages/api` routes take their verbs from `req.method` checks instead of always `ANY`.

- Packages tab: workspace packages drawn as cards with tier bars and dependency chips.
- `.proto` messages are read as data models (protobuf), replacing generated stub noise.

### Checked on large real repositories
- Flask-RESTX and Flask-RESTful class routes are read (Dify's API: 53 routes found before, 1,499 now). actix `web::resource` routes with `web::scope` prefixes are read.
- The container list is truer: copies of a compose file no longer hide the real one, services with no catalog image are told apart by start command, `MODE` and name, editor-tooling Dockerfiles and test doubles are left out of the headline.
- The headline says "AI system" only when the AI parts are a real share of the repository.
- Protobuf stubs, vendored and third-party folders are skipped. Source in languages without a parser (Java, C#, Kotlin, ...) is now reported as "Not read" instead of being silent.
- Parts with the same name are told apart by their folders instead of a counter.
- Kubernetes Deployments, StatefulSets and DaemonSets are read like compose services, and their env values link them (Online Boutique's whole service graph).
- Monorepo packages: every npm, Cargo, Python and Go package with its files, tiers and what imports or depends on what (in `architecture.json` and the Markdown export).
- Large repositories write compact JSON (Dify 168 MB to 79 MB); `--pretty` indents.
- Findings and open gaps: docs/design/stress-test-findings.md.

## [0.14.1] - 2026-11-27

### Every search path is shown
- A system with several searches now shows each one: vector search, each keyword search, and graph search, all feeding the fusion step. Nothing is picked over another.
- Explain asks about the selection by name. A 32 GB computer is offered the 7B suggestion.
- Hand-made agent loops, tool registries and `/chat/completions` clients are recognised, and the application's own model client wins over scripts and browser code.

## [0.14.0] - 2026-11-27

### AI pipelines
- Hybrid search shows both lanes side by side: keyword search (BM25) and dense vector search each lead into rank fusion, instead of one lane being picked.
- Graph-assisted retrieval is found: keyword hits that expand through an entity graph (entities, aliases, mentions, relations) show as their own step.
- Evidence checks ("is this enough to answer?") show as a decision with a loop back to retrieval, so adaptive retrieval reads as a loop, not a straight line.
- Rerankers such as Qwen3-Reranker and mxbai-rerank, PDF/OCR loaders, chunk size, and local model files (GGUF) are named in the pipeline.
- The whole project's source is read for pipeline steps, not only config files. Tests, docs and prose are skipped.
- A web page calling its own backend (`/v1/chat/completions`, `/api/chat`) is no longer shown as the language model.

### Export
- New `fknow export <repo>` and a "Copy summary" button in the app: a Markdown digest with size, tiers, Mermaid diagrams of the tiers, containers and AI pipeline, routes, data models and health, ready to paste into a README, a PR or a chat.

### Tiers
- Python, Go and Rust code that calls other services over HTTP is no longer sorted into the frontend. A FastAPI service is shown as the API, not the web page.

### Example runs
- Buttons that call a small helper such as `req("/api/ask")` now link to the backend route, so the run follows the click all the way through the pipeline.
- Pipeline steps in a run follow the data: both search lanes, then fusion, reranking, the evidence check and the answer.

### App
- Update pop-up: long release notes scroll inside the card, and the app checks again when you come back to the window.

## [0.13.1] - 2026-11-26

### App
- Update pop-up checks as soon as the app opens, retries if the network is not ready, and checks again when you return to the window.
- Local AI settings show what the models need and compare it with this computer. Installed models get a "Change file" button.
- "Explain" starts from a question about the selected item and its place in the code.

### Detection
- Vector search written as SQL (pgvector: `<=>`, HNSW indexes) and rank fusion (RRF) in code or config now appear in the AI pipeline next to the embedding model.
- Postgres full-text search with a "BM25-style" comment is named Postgres full-text, not BM25.

## [0.13.0] - 2026-11-26

### New name: FolderKnower
- Architekton is now **FolderKnower**. The app, installer, website and docs use the new name. The command line tool is now `fknow`.
- Quick install: `curl -fsSL folderknower.vercel.app/i | sh`, or on Windows `irm folderknower.vercel.app/i.ps1 | iex`.
- Updates now come from github.com/IamSamk/FolderKnower. Your settings and cache stay.

## [0.12.0] - 2026-11-26

### Limits from the code
- Named numbers in your code that bound behaviour (`CHUNK_SIZE = 800`, `HISTORY_TURNS = 6`, `ANSWER_TTL = 3600`) are read with the line that defines them, and shown in the Memory and context flow under "Limits written in the code".
- The Flow map key now draws small swatches instead of long bars.

## [0.11.0] - 2026-11-26

### Live shows only your project
- The Live tab no longer shows the whole computer. No system memory card, no machine-wide process list. It follows one process tree: the project you ran or attached to by port, with its children, containers and model servers it owns.
- Opening a folder inside a bigger project analyses only that folder.

## [0.10.0] - 2026-11-26

### Run your project
- The Live tab can now launch your project: it finds start commands (docker compose, npm/pnpm/yarn scripts, cargo run, python), shows the exact command and folder, and runs it only after you confirm. It tails the log, measures the whole process tree and each docker container live, and has a Stop button.
- Attach by port: lists what is listening on this computer and measures the process that owns the port.
- Everything in this panel is measured on this computer, not estimated. The browser demo stays simulated and says so.

### Diagrams
- The Flow map has a key explaining box kinds and arrows. An architecture diagram checklist (C4, ISO 42010, UML, cloud styles) is in docs/.

## [0.9.0] - 2026-11-26

### Workflow diagrams
- New **Flow** map in the System view: boxes in phases with arrows, like a hand-drawn architecture sheet. Three kinds: Request (one action step by step), AI pipeline (index once, then search, fuse, rerank, answer) and Memory and context (what is kept, what one model call is made of, caches and the KV cache). Every box links to the code that proves it.
- Simple, Standard and Deep control how much each box says.

### Fixes
- A container built `FROM nginx`, `FROM postgres` or from a llama.cpp image is now named for what it is, not guessed from the files in its folder.
- Code map edge labels show when zoomed in or selected, so they stop piling up.

## [0.8.0] - 2026-11-26

### Example run as a walkthrough
- Playing an example run now zooms onto each step, pulls back while the request travels to the next one, then zooms in again. Simple stays a little further back; Standard and Deep go right onto the function and show the few lines of code that ran.
- Code map stays the place to browse the structure; its Play button opens this walkthrough instead of drawing a second one.

### Fixes
- Screen transitions can no longer leave a half-drawn dark shape over the UI map.
- Custom BM25 code and BGE-M3 (BGEM3FlagModel, dense plus sparse) are now recognized in the AI pipeline, also when the model id only sits in a settings file or a compose command, and Postgres full-text (ts_rank) next to other AI parts counts as the keyword half of hybrid search.
- `re.search()` and a game's `embed()` no longer make a project look like RAG; search and embed calls need a vector or embedding library in the file.
- Whisper, Gemini, Ollama / LM Studio / llama.cpp URLs and text-to-speech are now listed as AI parts.
- Fewer false problems: `python-frontmatter`-style package names, `cv2` with any opencv package, `src` / `app` as local code, dynamic `import()` with a template string, `&` in JSX text, Dockerfile entry files under a copied sub-folder, Next standalone `server.js`.
- Top bar stays on one line at laptop widths; a big data diagram opens on its busiest table instead of at 16%.

## [0.7.0] - 2026-11-26

### FolderKnower explains itself
- The main example on the welcome screen is now FolderKnower's own code: a Tauri desktop app whose React window calls 21 Rust commands. The other examples (web app, AI app, broken project) sit in a quiet row underneath.
- The example is rebuilt from the repository at every release, and its sources open in the code view.

### Desktop apps
- Tauri `#[tauri::command]` functions and Electron `ipcMain.handle` channels are read as the app's native commands, and every `invoke("...")` / `ipcRenderer.invoke("...")` is linked from the window to the Rust or main-process code it runs.
- A call to a command that does not exist is reported in Problems.
- New project kind "Desktop app", with its own words in the System view: app window, native side, saved data, commands instead of routes.
- Features for desktop apps come from command names: `ai_install`, `ai_status`, `ai_remove` become one "AI" feature; `check_update` and `install_update` become "Update".
- Rust workspace crates resolve by their Cargo.toml name (`use ark_core::...`), so a Tauri app's crates land with its native side instead of in Shared.

### Memory map for native code
- GGUF model files kept on disk, model weights loaded by a local runtime process (RAM, or GPU memory when it offloads layers), the app data and cache folders, SQLite files (and in-memory SQLite), and state shared across commands.

### Use models you already have
- Each local AI part has "Use a file I have": point at a .gguf model or a llama-server program from LM Studio, Ollama, Hugging Face or your own llama.cpp build instead of downloading it.
- "Look on this computer" searches the usual folders and PATH and lists what it finds.
- Every file is checked first: it must be a GGUF model; the exact pinned model is confirmed by SHA-256 (Laya must be the exact file); embedding-only models are refused; llama-server must answer `--version`. A different chat model works for explanations and is labelled as not the tested one.
- Your files are only read. "Stop using" forgets the link and never deletes the file. The setup screen shows where downloads are saved.

### Fewer false alarms
- Sample projects in `fixtures/`, `testdata/` and `__fixtures__/` folders are no longer mapped as part of the app.
- Valid code the parser grammars miss (`export type * from`, a bare `&` in JSX text) is no longer reported as a syntax error.
- Imports of CSS, JSON and other asset files that exist are no longer reported as missing.
- Groups are named after their most specific folder (`ark-core`, not `crates`), and a large flat folder stays one group.

## [0.6.0] - 2026-11-26

### Depth toggle (System view)
- Simple: plain words for non-technical readers. Each box says what it is for ("Short-term memory: remembers recent things so repeats are instant") and which features it helps with. No code, ports or images.
- Standard: containers, the code inside them and the AI steps, as before.
- Deep: every file in each container, the packages that code imports, and the data each container keeps (GPU memory, RAM, disk) with how long it lives.

### Features
- The project is split into features by route family (`/todos/*`, `/auth/*`, `/ask`, `/ingest`). Each feature lists its routes, screens, own and shared files, tables, containers, AI steps and tech stack.
- Pick a feature to get its own diagram: everything else fades, code rows and AI steps narrow to that feature, and the example runs follow.
- Indexing and asking stay apart: an `/ingest` route gets the loader, splitter and embedder; `/ask` gets the agent, retriever and reranker it reaches through its imports.

### Memory map (new diagram next to System)
- Columns for GPU memory, RAM, disk, the user's browser and outside providers. Every entry shows who holds it (which container or process), how long it lives (per request, per session, until restart, kept) and what bounds it (maxmemory and eviction policy, TTL, list trim, keep_alive, gpu_memory_utilization, container limit).
- Covers model weights and KV cache (Ollama, vLLM, llama.cpp, transformers), vector indexes in RAM and their collections on volumes, BM25 indexes, embedding and reranker models, Redis history and caches, conversation memory, database tables, prompt caching at the provider, and localStorage / sessionStorage / IndexedDB in the browser.
- Each line links to the code or compose line it rests on.

### Broken code
- New Problems button lists what stops the code from running, found without running it: syntax errors with the line, relative imports of files that do not exist, packages imported but missing from requirements/pyproject/package.json, frontend calls to routes the backend never declares, compose start commands that name a missing file, and GPU code in a container with no GPU reserved.
- Analysis keeps going on broken files: functions before a syntax error still show up in the map, and broken files are marked in the System view.
- `fknow check <repo>` prints the same list and exits 1 when an error is found, for CI.
- New "Try a broken project" demo.

## [0.5.0] - 2026-11-26

### System (new first tab)
- Reads docker-compose files, Dockerfiles and nginx configs. Each container is a box with its image, ports, memory limit and GPU, and your code sits inside the container that builds it. The links between boxes come from env URLs, depends_on or proxy_pass.
- Memory split: how the compose limits divide your RAM, plus Redis maxmemory, Ollama keep-alive and parallelism, and vLLM GPU share.
- Example run: press Play, the screen preview types a question and presses the button, and the camera follows it through the proxy, the route, your memory/cache code, the tables, the AI pipeline and the containers it calls, then back. Each step shows the line that proves it.
- Without a compose file, the boxes are your code tiers.

### Grounded AI tool
- `fknow run <repo>` returns the same example run as JSON (or `--text`) so a model can narrate it using only proven hops.

### UI map
- Screens on the left, where each element goes on the right (backend route with its tables and container, browser-only, or not wired), joined by wires. "Play run" jumps to the System view.

### DSA tools (new sidebar)
- Structures in your code, structures hidden inside your tools (vector index graph, inverted index, top-k heap, agent state graph, ring buffer, LRU, KV block table, route trie, B-tree), real-life problems mapped to structures and to functions in your project, and slow spots.

### Recognition
- Hybrid search: sparse vectors (SPLADE, fastembed), Qdrant prefetch + RRF, Weaviate hybrid, Postgres full-text. Redis capped history and TTL caches.

## [0.4.0] - 2026-11-26

### How it works (new tab)
- AI pipeline: recognizes RAG, hybrid search, agents and agentic RAG, and draws them in lanes with the real settings from your code (chunk size, overlap, embedding model, top-k, reranker, model, context window). "Play a request" walks a question through every step.
- Data structures: finds stacks, queues, heaps, trees, graphs, recursion, memoization and binary search, and shows each one as a small animation.
- Memory and caching: names the techniques your code uses (PagedAttention, prefix caching, KV cache quantization, attention sinks, prompt caching), with a transformer walk-through and a KV cache calculator.
- Libraries: about 58 known AI and data libraries explained in one line each, plus Google OKF knowledge folders.

### Workflow button
- At every zoom level: the clean path through a function in green, decisions in amber, possible error exits in red, with a step-by-step player.

### Live (new tab)
- Memory, every CPU core, top processes with trends, one process's memory explained, its threads, and local model servers (Ollama, llama-server, vLLM) with KV cache usage. No admin rights needed.

### Demo
- New AI demo project on the welcome screen: RAG + agent + a tiny GPT.

## [0.3.2] - 2026-11-25

### Updates
- New "Check for updates" button in the top bar. Tells you when you are already on the latest version.
- This release is the first one delivered to 0.3.1 through the new update pop-up.

### Website
- Download buttons always point at the newest release, with file sizes, read live from GitHub.
- New Releases page with every version's notes and installers.
- New Code signing policy page explaining what is signed and how to verify a download.

## [0.3.1] - 2026-11-25

### Updates
- Auto-update now actually ships: releases include a signed `latest.json` and per-platform signatures, so installed apps find new versions on their own.
- New update pop-up with release notes, a real download progress bar, Later and Skip this version.
- Checks 4 seconds after launch and every 6 hours. Packages are signature-checked before install.
- Windows installs updates in passive mode (progress only, no wizard).

### Trust
- Every release lists `SHA256SUMS.txt` and carries GitHub build-provenance attestations.
- Release pipeline ready for free Windows signing (SignPath Foundation) and GPG-signed Linux AppImages.
