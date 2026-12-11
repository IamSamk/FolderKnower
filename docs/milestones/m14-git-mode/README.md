# M14: Git mode

Goal: a real Git mode. You switch it on, the whole app turns green, and the repo's own
`.git` shows how the project changed: boxes and arrows added, removed or changed down to
single functions, branch by branch, with help to pick commits and to find stable versions.

Today (v0.15) there is a History strip on Diagrams: pick a commit, see that version, read a
one-line banner. It does not show the change on the map, has no branches or tags, no
remote, and no way to move a commit. This milestone replaces it.

## Rules

- Read-only by default. Nothing changes the repo until the person confirms.
- Uses the `git` command only. No network call except what the person starts (fetch is not
  in scope; the remote URL is only stored and shown).
- Every version is analysed like the open folder (cached by tree hash).
- Follow `docs/design/principles.md`. One accent colour per mode: Git mode is green.
- Calm motion: 200 to 320 ms ease-out, no hard cuts. Sounds are owned by the feel thread.

## What Git mode is

1. A toggle in the top bar (branch icon). On: `<html data-mode="git">`, the palette shifts to
   green (OKLCH, dark and light), a slim Git bar appears under the top bar.
2. The Git bar holds: branch picker, a compare pair (base and head), a legend, Exit.
3. Left panel (Git panel) holds: commits of the chosen branch, tags and stable marks,
   remote URL, changed files for the chosen commit.
4. Diff marks on every view that draws the code (Code map, Diagrams):
   - green box or arrow: added
   - red ghost box (struck, dashed): removed
   - amber box: changed
   - grey: unchanged (dimmed when "only changes" is on)
5. Compare is between any two commits, not only "then vs now". Default: parent vs commit.

## Stable versions

A commit is marked stable when any of these hold, shown with the reason:
- it has a release tag (`v1.2.3` or any tag),
- it is the newest commit of a branch (tip),
- its integrity grade is A or B and no later commit within 7 days lowers it by 10 or more.
Integrity scores come from the existing per-tree cache. No score is invented.

## Remote URL

`origin` is read from `.git/config`. If there is no remote, the panel shows an input.
Saving runs `git remote add origin <url>` after validating the URL shape (https, ssh,
git@host:path). It never pushes. The URL is used to link each commit to its page.

## Cherry-pick

- Pick a commit and see the preview first: the files and functions its own change adds,
  removes or changes (a graph diff against its parent; nothing is applied for the preview).
- Apply only after the person presses the confirm button; the API refuses without a
  `confirmed` flag. Merge commits are refused.
- Applies in a separate `git worktree` on a new branch `fknow/pick-<short sha>` made from
  HEAD, so the open checkout, its branch and any unsaved changes are never touched. On a
  conflict the worktree and branch are removed and the colliding files are named.
  Merging the new branch is the person's choice.
- One commit at a time. Several at once is future work.

## Phases (micro commits each). Status: 1 to 7 shipped on main, unreleased

1. Rust: `ark_core::gitmode`: refs, tags, remote get/set, compare, stable, cherry-pick. Tests on temp repos.
2. CLI and Tauri commands, TS client, store (`gitMode`, `compare`).
3. Green mode theme, toggle, Git bar, legend.
4. Git panel: commits, branches, tags, stable marks, remote input.
5. Diff marks on Code map and Diagrams (reuse proposal marks).
6. Cherry-pick preview and confirm.
7. Docs, tests, changelog, retire the old History pill.

## Not in scope here

MCP skills such as `/fkplan` and `/fksee`, the legend for all colour schemes, sounds, and
the file explorer for non-code files. Other threads own them. Git mode exposes its compare
as data so they can reuse it.

## Open question for the person

The Live tab and the UI map read the running app, not Git. Git mode leaves them as they are.
