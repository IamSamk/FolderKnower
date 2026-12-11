# Git mode

Git mode shows how a project changed, using the `.git` folder that is already in it. Open a
folder that is a Git checkout, then press **Git** in the top bar. The whole app turns green
so you can tell you are looking at history, not at the project as it is now. Press **Exit**
to go back. Nothing here changes your files, except a cherry-pick you confirm.

## What you see

- **Git bar** (under the top bar): which two versions are compared, how many files and
  functions changed, the integrity grade before and after, **Back to now** and **Exit**.
- **Git panel** (left): the remote address, a branch or tag picker, the commits, the legend,
  and the files the picked commit changed.
- **Marks on the maps.** On the Code map every box of the picked version is marked against
  the one before it:

  | Colour | Meaning |
  | --- | --- |
  | Green, solid | Added in this version |
  | Amber | Changed: its code, signature or complexity moved |
  | Red, dashed, struck | Removed. Drawn where it was, in its file or subsystem |
  | No mark | Not touched |

  Tier and subsystem boxes show a count of changed files (`+2 ~3 -1`). Click a changed file
  in the panel to open it on the Code map. The Diagrams tab and the downloads show the picked
  version.

## Pick versions

- Click a commit: the map shows that commit, compared with its parent.
- **Compare from here** on one commit, then click another: the map shows the second against
  the first. Click again to clear.
- Change branch or tag with the picker. Remote branches are listed too.
- **Score** rates integrity at each commit, newest first (each version is analysed once).

## Stable versions

A shield marks a commit that looks stable, with the reason on hover:

1. it has a release tag,
2. it is the tip of a branch,
3. its integrity grade is A or B and no commit in the next 7 days drops it by 10 or more
   (only commits you have scored count; none is guessed).

## No remote?

If `.git` has no remote, the panel has an input. Type `https://github.com/owner/repo` (or
`git@github.com:owner/repo.git`). It runs `git remote add origin ...` and never contacts the
address. With a GitHub, GitLab, Bitbucket or Codeberg address, each commit gets an **Open on
remote** link.

## Cherry-pick

**Cherry-pick…** on a commit shows what it would change, then asks. Only **Yes, pick it**
does anything, and it works in a separate worktree: a new branch `fknow/pick-<id>` is made
from your current commit with the picked commit on top. Your open branch and your unsaved
changes stay as they are. Merge commits are refused. If the change collides with your branch,
nothing is kept and the files that collide are named.

## Changes list

Under the commit list, **Changes** names every file and function that changed. Click a row
and the Code map flies to that box, opens the right subsystem and lights the box. Use the
arrows, or the counter, to step to the next or previous change. Removed code is drawn where
it was, as a struck box.

## Progress

Comparing and rating read the old code, so they can take a while. A bar shows the percentage
and a **Cancel** button stops the work. Git and the other helper programs start without a
console window, so nothing flashes on Windows.

## From a terminal

```
fknow git <repo> --refs               # branches, tags, remote
fknow git <repo> --head <branch|tag|commit> [--base <ref>] [--json]
fknow history <repo> [--at <commit>]  # the older commands still work
```

A revision must be a branch or tag the repository lists, or a commit id; other text is
refused, so it cannot be read as a Git option.
