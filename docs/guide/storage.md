# Storage: see what is in any folder

The **Storage** tab works like a file explorer such as WinDirStat or `tree`. It shows how much
space each kind of file uses, and where it is. It works on any folder: a code project, a
folder of videos, a downloads folder, a dataset.

Code, config and docs are not the main point of this tab. They have the Code map. Everything
else (video, images, PDFs, archives, datasets, models, databases) gets a size and a place, but
no map. In a code project, these files are usually storage and assets.

## What you see

1. **Summary.** File count, total size, and how much of it is storage and assets.
2. **Kind bar and chips.** One colour per kind. Click a chip to show only that kind in the
   map and the tables. Click it again to clear. A dashed chip is a kind the Code map covers.
3. **Size map.** Each tile is a folder or a file. Bigger tile means more space. The colour is
   the kind that takes the most space inside. Click a folder to open it. Use the path above
   the map to go back up.
4. **By type.** Every file extension with its size, count and what FolderKnower does with it.
5. **Largest files.** The biggest files in the folder.

The **Legend** button (the "i" in the top bar) explains the colours and the four levels:
Code map, Read as text, Counted but not parsed yet, and Detected by size.

## When it opens by itself

If you open a folder with no source code in it, FolderKnower opens the Storage tab instead of
the Code map. In a code project, the **Storage tier** on the Code map lists the biggest asset
kinds and has an **Open Storage** button.

## What it skips

To stay fast, the survey skips dependency and build folders (`node_modules`, `target`,
`.venv`, `.git` and more). It names them at the bottom of the tab and does not measure them.
It does count files that `.gitignore` hides, because they still use space. It stops at 40,000
files and says so. Pick a smaller folder for the full picture.

Your files are never changed, uploaded or opened beyond the first 512 bytes of files with a
name it does not know.

## From a terminal

```
fknow storage <folder>            # text report
fknow storage <folder> --json     # the same data as JSON
fknow storage <folder> --top 30   # more rows in each list
```

## Every file type

[docs/file-types.md](../file-types.md) lists every extension FolderKnower knows, which kind
it belongs to, and whether it is parsed, read, counted or only detected.
