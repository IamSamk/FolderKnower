# M13: Live UI map (rendered component crops)

Goal: in the UI map, show the real rendered button, search field, etc. (a tight crop of that
one element, not the page), each linked to its source line and handler. Ctrl-click opens the
page in an inspect window (hover an element: tag, size in px, source file:line; click: jump to
it in Code map). When the frontend cannot run, the current mock UI map stays.

## Research (Dec 2026)

| Question | Finding | Decision |
|---|---|---|
| Element → source line, React | React 19 removed `fiber._debugSource` (facebook/react#28265, #29092). Dev builds keep `fiber._debugStack`, an `Error` whose stack frame is the JSX call site. bippy 0.7 / react-grab 0.2 resolve it through the dev server's source map. | Probe reads `_debugSource` (React ≤18) or parses `_debugStack`, fetches the module, decodes its inline source map (VLQ) to the original line. |
| Vue / Svelte | Vue dev: `el.__vueParentComponent.type.__file`. Svelte dev: `el.__svelte_meta.loc {file,line,column}`. | Read both. |
| Gradio / Streamlit / plain HTML | No dev source info in the DOM (Gradio ships compiled Svelte). | Match by tag + visible label/placeholder/aria-label against parsed UI elements; unmatched crops are still shown as "rendered, not linked". |
| Driving a browser | chromiumoxide 0.9 / chromey 3 / headless_chrome 1.0 all need tokio or big trees. CDP is JSON over one WebSocket. | Own tiny sync CDP client on `tungstenite` 0.30: launch the system Chromium-family browser (Edge on Windows is always present; Chrome/Chromium/Brave elsewhere; `FOLDERKNOWER_BROWSER` override) headless with a throwaway profile, `Page.captureScreenshot` with `clip` = element box, scale 2. |
| Crop only the element | `clip {x,y,width,height,scale}` in CDP + `captureBeyondViewport`. | 4 px padding, max 640×240 so a full-width form is still a strip, not the page. |
| Inspect mode | Chrome DevTools overlay needs a debugger UI; react-grab/LocatorJS do it as an in-page overlay. | Tauri `WebviewWindow` on the localhost URL with an `initialization_script` overlay. No IPC is granted to the page: a pick navigates to `https://folderknower.pick/?…`, which `on_navigation` blocks and turns into an event for the main window. |
| Which frontends are viewable | package.json deps (vite, next, react-scripts, @remix-run, astro, @sveltejs/kit, nuxt, @angular/core, vue, svelte, solid-js), python `gradio` / `streamlit` imports, root `index.html`. | `ark-preview::detect` returns target, dir, start command and default port. |

## Flow

1. UI map shows a "Live" bar when a viewable frontend is detected: start command + port.
2. User either starts it from the bar (existing confirm-the-exact-command runner) or says it is
   already running; we look for a listening port, else use the default.
3. Capture: open `/` plus client routes found in the code (max 12 pages), wait for network
   idle, run the probe, match each DOM element to a parsed `UiElement`, crop.
4. Crops are cached per project in the app cache dir (not the user's repo) and loaded into the
   store as `previews`. UI map swaps mocks for crops. `lib/preview.ts` gives Code map
   `previewForFn/File` and `isRendered` so rendered components can get their own border and a
   hover preview.
5. Ctrl-click any element or screen: inspect window at that page.

## Safety

- Nothing runs without the user confirming the exact command (same as Run).
- The browser is headless, uses a temp profile, only loads `localhost`/`127.0.0.1` URLs.
- The inspect window gets no Tauri capability; picks come back through blocked navigation.

## Checklist

- [x] Research
- [x] Design
- [x] `ark-preview` crate: detect, browser find, CDP client, probe, matcher, capture
- [x] `fknow preview` CLI (used for tests)
- [x] Desktop commands: `preview_detect`, `preview_capture`, `preview_load`, `inspect_open`
- [x] UI map Live bar, crops, Ctrl-click inspect, fallback
- [x] `lib/preview.ts` for Code map
- [x] Test against Vite+React 19 fixture in headless Chromium

## Status (2026-12-08)

Verified in headless Chromium: Vite 8 + React 19 fixture, 3/3 elements cropped and linked to
the exact JSX line; FolderKnower's own UI, 6 of 7 linked by source line. Inspect overlay hover
and pick verified in Playwright. Not yet verified on a real Windows/WebView2 inspect window,
Next.js (webpack/turbopack stack URLs) or Gradio.
