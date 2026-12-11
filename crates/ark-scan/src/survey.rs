//! Storage survey: a file-explorer view of a folder, like `tree` or WinDirStat.
//!
//! Every file is sorted into a [`FileKind`] and measured. Nothing is parsed or hashed,
//! so a survey is fast. It skips the same folders as [`crate::scan`] (dependencies,
//! build output, system folders) and stops at the same caps. Files are counted even when
//! `.gitignore` hides them, because ignored data and build output still use disk space.

use std::{collections::BTreeMap, fs, io::Read, path::Path, sync::atomic::Ordering};

use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};

use crate::{
    DENY_DIRS, SYSTEM_TOP_DIRS, ScanError, ScanOptions,
    kinds::{FileKind, Support, classify, sniff},
};

/// Folders deeper than this are folded into their parent in the tile tree.
const TREE_DEPTH: usize = 6;
/// Tiles kept per folder; the rest become one "smaller files" tile.
const TREE_WIDTH: usize = 14;
const LARGEST: usize = 25;
const TOP_TYPES: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindStat {
    pub kind: FileKind,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeStat {
    /// Extension without the dot, or the label for files with none.
    pub ext: String,
    pub label: String,
    pub kind: FileKind,
    pub support: Support,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BigFile {
    pub path: String,
    pub bytes: u64,
    pub kind: FileKind,
    pub label: String,
}

/// One tile of the treemap: a folder, a file, or the leftover small files of a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tile {
    pub name: String,
    /// Path from the root; empty for the root.
    pub path: String,
    pub bytes: u64,
    pub files: u64,
    /// The kind that takes the most space in this tile.
    pub kind: FileKind,
    /// `None` for a file or the leftover tile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<Tile>>,
    /// True for the tile that stands for many small files.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Survey {
    pub files: u64,
    pub bytes: u64,
    pub kinds: Vec<KindStat>,
    pub types: Vec<TypeStat>,
    pub largest: Vec<BigFile>,
    pub tree: Tile,
    /// Folders left out on purpose (dependencies, build output), by name.
    pub skipped_dirs: BTreeMap<String, u32>,
    /// Bytes in non-code files: media, data, models, archives. The "storage" share.
    pub storage_bytes: u64,
    pub truncated: Option<String>,
}

#[derive(Default)]
struct Dir {
    dirs: BTreeMap<String, Dir>,
    files: Vec<(String, u64, FileKind)>,
}

impl Dir {
    fn insert(&mut self, parts: &[&str], size: u64, kind: FileKind) {
        match parts {
            [] => {}
            [name] => self.files.push(((*name).to_owned(), size, kind)),
            [head, rest @ ..] => self
                .dirs
                .entry((*head).to_owned())
                .or_default()
                .insert(rest, size, kind),
        }
    }

    /// Fold into a tile. Returns the tile and the bytes per kind below it.
    fn tile(&self, name: &str, path: &str, depth: usize) -> (Tile, BTreeMap<FileKind, u64>) {
        let mut by_kind: BTreeMap<FileKind, u64> = BTreeMap::new();
        let mut parts: Vec<Tile> = Vec::new();
        let mut total_files = 0u64;
        for (n, d) in &self.dirs {
            let p = join(path, n);
            let (t, k) = d.tile(n, &p, depth + 1);
            for (kind, b) in k {
                *by_kind.entry(kind).or_default() += b;
            }
            total_files += t.files;
            parts.push(t);
        }
        for (n, size, kind) in &self.files {
            *by_kind.entry(*kind).or_default() += size;
            total_files += 1;
            parts.push(Tile {
                name: n.clone(),
                path: join(path, n),
                bytes: *size,
                files: 1,
                kind: *kind,
                children: None,
                rest: false,
            });
        }
        let bytes = by_kind.values().sum();
        parts.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
        let children = if depth >= TREE_DEPTH {
            None
        } else {
            Some(squash(parts, path))
        };
        let kind = by_kind
            .iter()
            .max_by_key(|(_, b)| **b)
            .map_or(FileKind::Other, |(k, _)| *k);
        (
            Tile {
                name: name.to_owned(),
                path: path.to_owned(),
                bytes,
                files: total_files,
                kind,
                children,
                rest: false,
            },
            by_kind,
        )
    }
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}/{name}")
    }
}

/// Keep the biggest tiles, merge the tail into one "smaller files" tile.
fn squash(mut parts: Vec<Tile>, path: &str) -> Vec<Tile> {
    if parts.len() <= TREE_WIDTH {
        return parts;
    }
    let tail = parts.split_off(TREE_WIDTH - 1);
    let mut by_kind: BTreeMap<FileKind, u64> = BTreeMap::new();
    for t in &tail {
        *by_kind.entry(t.kind).or_default() += t.bytes;
    }
    parts.push(Tile {
        name: format!("{} smaller items", tail.len()),
        path: path.to_owned(),
        bytes: tail.iter().map(|t| t.bytes).sum(),
        files: tail.iter().map(|t| t.files).sum(),
        kind: by_kind
            .iter()
            .max_by_key(|(_, b)| **b)
            .map_or(FileKind::Other, |(k, _)| *k),
        children: None,
        rest: true,
    });
    parts
}

/// Survey `root`. See the module docs for what is skipped.
pub fn survey(root: &Path, opts: &ScanOptions) -> Result<Survey, ScanError> {
    survey_with(root, opts, &|_, _| {})
}

/// Like [`survey`], reporting `(entries visited, files counted)` every few hundred entries.
pub fn survey_with(
    root: &Path,
    opts: &ScanOptions,
    on_progress: &dyn Fn(u64, u64),
) -> Result<Survey, ScanError> {
    if !root.is_dir() {
        return Err(ScanError::NotADirectory(root.to_path_buf()));
    }
    let is_fs_root = root.parent().is_none();
    let walker = WalkBuilder::new(root)
        .follow_links(false)
        .hidden(false)
        .git_ignore(false)
        .git_global(false)
        .git_exclude(false)
        .ignore(false)
        .parents(false)
        .require_git(false)
        .filter_entry(move |e| {
            let name = e.file_name().to_string_lossy();
            if e.depth() == 0 || !e.file_type().is_some_and(|t| t.is_dir()) {
                return true;
            }
            !(DENY_DIRS.contains(&name.as_ref())
                || (is_fs_root && e.depth() == 1 && SYSTEM_TOP_DIRS.contains(&name.as_ref())))
        })
        .build();

    let mut tree = Dir::default();
    let mut kinds: BTreeMap<FileKind, (u64, u64)> = BTreeMap::new();
    let mut types: BTreeMap<String, TypeStat> = BTreeMap::new();
    let mut largest: Vec<BigFile> = Vec::new();
    let (mut files, mut bytes, mut visited) = (0u64, 0u64, 0u64);
    let mut truncated = None;
    for entry in walker.flatten() {
        visited += 1;
        if visited.is_multiple_of(256) {
            if opts
                .cancel
                .as_ref()
                .is_some_and(|c| c.load(Ordering::Relaxed))
            {
                return Err(ScanError::Cancelled);
            }
            on_progress(visited, files);
        }
        if visited > opts.max_entries {
            truncated = Some(format!(
                "Stopped after looking at {} folders and files. Pick a smaller folder to see everything.",
                opts.max_entries
            ));
            break;
        }
        if files >= opts.max_files as u64 {
            truncated = Some(format!(
                "Stopped after {} files. Pick a smaller folder to see everything.",
                opts.max_files
            ));
            break;
        }
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Ok(rel) = entry.path().strip_prefix(root) else {
            continue;
        };
        let rel = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let c = classify(&rel).unwrap_or_else(|| {
            let mut head = [0u8; 512];
            let n = fs::File::open(entry.path())
                .and_then(|mut f| f.read(&mut head))
                .unwrap_or(0);
            sniff(&head[..n])
        });
        files += 1;
        bytes += size;
        let k = kinds.entry(c.kind).or_default();
        k.0 += 1;
        k.1 += size;
        let name = rel.rsplit('/').next().unwrap_or(&rel);
        let ext = name
            .rsplit_once('.')
            .filter(|(s, _)| !s.is_empty())
            .map_or_else(|| c.label.to_lowercase(), |(_, e)| e.to_ascii_lowercase());
        let t = types.entry(ext.clone()).or_insert_with(|| TypeStat {
            ext,
            label: c.label.clone(),
            kind: c.kind,
            support: c.support,
            files: 0,
            bytes: 0,
        });
        t.files += 1;
        t.bytes += size;
        largest.push(BigFile {
            path: rel.clone(),
            bytes: size,
            kind: c.kind,
            label: c.label.clone(),
        });
        if largest.len() > LARGEST * 4 {
            largest.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
            largest.truncate(LARGEST);
        }
        let parts: Vec<&str> = rel.split('/').collect();
        tree.insert(&parts, size, c.kind);
    }
    largest.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    largest.truncate(LARGEST);

    let mut kinds: Vec<KindStat> = kinds
        .into_iter()
        .map(|(kind, (files, bytes))| KindStat { kind, files, bytes })
        .collect();
    kinds.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.kind.cmp(&b.kind)));
    let storage_bytes = kinds
        .iter()
        .filter(|k| k.kind.is_storage())
        .map(|k| k.bytes)
        .sum();
    let mut types: Vec<TypeStat> = types.into_values().collect();
    types.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.ext.cmp(&b.ext)));
    types.truncate(TOP_TYPES);

    let name = root.file_name().map_or_else(
        || root.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let (tile, _) = tree.tile(&name, "", 0);
    Ok(Survey {
        files,
        bytes,
        kinds,
        types,
        largest,
        tree: tile,
        skipped_dirs: skipped_dirs(root, is_fs_root),
        storage_bytes,
        truncated,
    })
}

/// Names of the known heavy folders that exist at the top of the project. Not measured.
fn skipped_dirs(root: &Path, is_fs_root: bool) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let Ok(rd) = fs::read_dir(root) else {
        return out;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let denied = DENY_DIRS.contains(&name.as_str())
            || (is_fs_root && SYSTEM_TOP_DIRS.contains(&name.as_str()));
        if denied && e.file_type().is_ok_and(|t| t.is_dir()) {
            out.insert(name, 1);
        }
    }
    out
}

/// Human size: `1.4 GB`, `12 MB`, `800 B`.
pub fn human(b: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}

fn bar(share: f64) -> String {
    let n = (share * 20.0).round() as usize;
    format!("{}{}", "#".repeat(n.min(20)), ".".repeat(20 - n.min(20)))
}

/// Plain-text report: kinds with a bar, top types, the folder tree two levels deep and
/// the largest files. This is what `fknow storage` prints.
pub fn text(s: &Survey, top: usize) -> String {
    let mut o = format!("{} files, {}\n", s.files, human(s.bytes));
    if let Some(t) = &s.truncated {
        o.push_str(&format!("(partial) {t}\n"));
    }
    o.push_str("\nBy kind\n");
    for k in &s.kinds {
        let share = if s.bytes == 0 {
            0.0
        } else {
            k.bytes as f64 / s.bytes as f64
        };
        o.push_str(&format!(
            "  {:<24} {} {:>9} {:>7} files\n",
            k.kind.title(),
            bar(share),
            human(k.bytes),
            k.files
        ));
    }
    o.push_str("\nBy type\n");
    for t in s.types.iter().take(top) {
        o.push_str(&format!(
            "  .{:<10} {:<26} {:>9} {:>7} files  [{}]\n",
            t.ext,
            t.label,
            human(t.bytes),
            t.files,
            t.support.title()
        ));
    }
    o.push_str("\nFolders\n");
    tree_lines(&s.tree, 0, top, &mut o);
    o.push_str("\nLargest files\n");
    for f in s.largest.iter().take(top) {
        o.push_str(&format!(
            "  {:>9}  {}  ({})\n",
            human(f.bytes),
            f.path,
            f.label
        ));
    }
    if !s.skipped_dirs.is_empty() {
        let names: Vec<&str> = s.skipped_dirs.keys().map(String::as_str).collect();
        o.push_str(&format!("\nLeft out, not measured: {}\n", names.join(", ")));
    }
    o
}

fn tree_lines(t: &Tile, depth: usize, top: usize, o: &mut String) {
    o.push_str(&format!(
        "  {}{} {} ({})\n",
        "  ".repeat(depth),
        t.name,
        human(t.bytes),
        t.kind.title()
    ));
    if depth >= 1 {
        return;
    }
    for c in t
        .children
        .iter()
        .flatten()
        .filter(|c| c.children.is_some() || c.rest)
        .take(top)
    {
        tree_lines(c, depth + 1, top, o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, bytes: usize) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![b'x'; bytes]).unwrap();
    }

    #[test]
    fn sorts_and_sums() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        write(r, "src/main.rs", 100);
        write(r, "assets/intro.mp4", 5000);
        write(r, "assets/logo.png", 300);
        write(r, "data/train.csv", 2000);
        write(r, "node_modules/x/index.js", 99999);
        write(r, "notes", 10);
        write(r, ".gitignore", 5);
        let s = survey(r, &ScanOptions::default()).unwrap();
        assert_eq!(s.files, 6);
        assert_eq!(s.bytes, 7415);
        let get = |k| s.kinds.iter().find(|x| x.kind == k).map(|x| x.bytes);
        assert_eq!(get(FileKind::Video), Some(5000));
        assert_eq!(get(FileKind::Dataset), Some(2000));
        assert_eq!(get(FileKind::Text), Some(10), "unknown name is sniffed");
        assert_eq!(s.skipped_dirs.keys().collect::<Vec<_>>(), ["node_modules"]);
        assert_eq!(s.largest[0].path, "assets/intro.mp4");
        assert_eq!(s.tree.bytes, 7415);
        assert_eq!(s.tree.kind, FileKind::Video);
        assert_eq!(s.storage_bytes, 5000 + 300 + 2000 + 10);
        let t = text(&s, 5);
        assert!(t.contains("Video") && t.contains("intro.mp4"), "{t}");
        assert_eq!(human(1536), "1.5 KB");
    }

    #[test]
    fn counts_gitignored_files_and_caps() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        write(r, ".gitignore", 0);
        fs::write(r.join(".gitignore"), "big/\n").unwrap();
        write(r, "big/a.bin", 10);
        for i in 0..5 {
            write(r, &format!("f{i}.txt"), 1);
        }
        let s = survey(r, &ScanOptions::default()).unwrap();
        assert!(s.largest.iter().any(|f| f.path == "big/a.bin"));
        let capped = survey(
            r,
            &ScanOptions {
                max_files: 3,
                ..ScanOptions::default()
            },
        )
        .unwrap();
        assert_eq!(capped.files, 3);
        assert!(capped.truncated.is_some());
    }

    #[test]
    fn wide_folders_fold_into_one_tile() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..30 {
            write(d.path(), &format!("f{i:02}.png"), 10 + i);
        }
        let s = survey(d.path(), &ScanOptions::default()).unwrap();
        let kids = s.tree.children.as_ref().unwrap();
        assert_eq!(kids.len(), TREE_WIDTH);
        assert!(kids.last().unwrap().rest);
        assert_eq!(kids.iter().map(|t| t.bytes).sum::<u64>(), s.bytes);
    }
}
