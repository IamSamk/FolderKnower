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

## Checking quality

- `integrity` before and after a refactor. Quote the grade and the dimension that moved.
- `check` after edits made outside proposals, to catch broken imports and missing
  packages without running the app.

## Rules

- Only claim a call path exists if `impact` or `find` returned it.
- Paths are repository-relative with `/` separators.
- `list_proposals` and `get_proposal` read earlier proposals; ids are stable for the same
  edit on the same code.
