---
name: folderknower
description: Use when changing code in a repository that has the FolderKnower MCP server (fknow): look up architecture, check what a change breaks, and submit changes as reviewable proposals.
---

# FolderKnower

The `fknow` MCP server knows this repository's architecture from static analysis. Every
answer cites `path:line`. It never runs code and never writes source files.

## Before you change anything

1. `overview` once per task: what the project is, its tiers, features and grade.
2. `find` the function, file or route you will touch. Use the returned `id` from now on.
3. `impact` on each function you will change. Every caller in the result is code you
   may have to update or at least re-read.

## Making the change

- If the user wants to review the change in FolderKnower, or asked for a "proposal",
  call `propose_change` instead of editing files. Prefer `replacements` with an `oldText`
  that appears once; send `content` only for new files or full rewrites.
- Read the result before replying:
  - `syntaxErrors` on a file: fix and propose again.
  - `atRisk`: callers of a function you removed or re-signed. Include their fixes in the
    same proposal, or say why they are safe.
  - `integrityAfter` lower than `integrityBefore`: say which offender you added, or split
    the function until the score holds.
- Tell the user the proposal id and title. Do not also write the files unless they ask.

## Requests from the Code map

The user can turn on Edit in FolderKnower's Code map, select a box and press Ctrl+K to
ask for a change there. Those asks wait in `list_requests`, each with the box's code,
callers, callees and integrity problems. When the user says "answer my request" (or
similar), read it, then call `propose_change` with `request` set to its id. Never edit
the files directly for a request.

A request with `refines` asks to rework an earlier proposal: read it with `get_proposal`,
keep what still fits, and propose the replacement with `request` set; the old proposal is
removed when the new one is saved.

Before writing a new feature from scratch, call `where_would_this_go` with the feature in
plain words to pick its file, then `impact` on the nearest function.

## Plans and slash commands

The server also ships slash commands (MCP prompts): `/fkplan <task>`, `/fksee [what]`,
`/fkhistory [range]`, `/fkreview` (shown by clients as `/mcp__fknow__fkplan` and similar).

- Plan first: `find` and `impact` what you will touch, then `save_plan` with small steps.
  Each step has a `kind` (add, change, remove, check) and `targets`: function ids, file
  paths, or new paths. Then `show` kind `plan` so the open FolderKnower window marks every
  target on the Code map, down to single functions. Do not write code until asked.
- Link a step to its proposal by calling `save_plan` again with `replaces` set.
- Past changes: `history` lists commits with scores; with `from` (and `to`) it returns the
  functions added, removed and changed. `show` kind `history` opens that version.
- `show` only writes `.fknow/focus.json`; the window polls it. No window open, no harm.

## Checking quality

- `expectations` before proposing; if a proposal's `expectations` shows one that breaks,
  fix the edit or say why. `check_expectation` tests a rule the user states in chat.

- `integrity` before and after a refactor. Quote the grade and the dimension that moved.
- `check` after edits made outside proposals, to catch broken imports and missing
  packages without running the app.

## Rules

- Only claim a call path exists if `impact` or `find` returned it.
- Paths are repository-relative with `/` separators.
- `list_proposals` and `get_proposal` read earlier proposals; ids are stable for the same
  edit on the same code.
