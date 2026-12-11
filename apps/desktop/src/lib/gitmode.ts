// Git mode client: branches, tags, remote, compare of two commits, stable marks and
// cherry-pick. Mirrors `ark_core::gitmode`; the desktop app runs it through Tauri.

import type { SystemArchitectureGraph } from "../gen/SystemArchitectureGraph";
import type { Change, Commit, GraphDiff, Score } from "./history";
import { canTravel } from "./history";

export { canTravel };

export interface Ref {
  name: string;
  sha: string;
}
export interface Refs {
  current: string | null;
  head: string;
  branches: Ref[];
  tags: Ref[];
}
export interface GitInfo {
  refs: Refs;
  remote: string | null;
  web: string | null;
}
export interface Stable {
  sha: string;
  reason: string;
}
export interface Branch {
  commits: Commit[];
  scores: Score[];
  stable: Stable[];
}
export interface Compare {
  base: string;
  head: string;
  diff: GraphDiff;
}
export interface Compared {
  before: SystemArchitectureGraph;
  after: SystemArchitectureGraph;
  compare: Compare;
}
export interface Picked {
  branch: string;
  sha: string;
}

async function call<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const gitCancel = () => call<void>("git_cancel", {});

/** Percent (0 to 100) updates for the version being read. Returns the unsubscribe. */
export async function onGitProgress(fn: (pct: number) => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<{ pct: number }>("git-progress", (e) => fn(e.payload.pct));
}

/** True when an error is the person pressing Cancel, not a failure. */
export const wasCancelled = (e: unknown) => /cancel/i.test(String(e));

export const gitInfo = (root: string) => call<GitInfo>("git_info", { root });
export const gitBranch = (root: string, name: string, limit = 300) =>
  call<Branch>("git_branch", { root, name, limit });
/** `base` null: compare the head with its first parent. */
export const gitCompare = (root: string, base: string | null, head: string) =>
  call<Compared>("git_compare", { root, base, head });
export const gitSetRemote = (root: string, url: string) =>
  call<void>("git_set_remote", { root, url });
export const gitPickPreview = (root: string, sha: string) =>
  call<Compare>("git_pick_preview", { root, sha });
/** `confirmed` is true only after the person pressed the confirm button. */
export const gitPickApply = (root: string, sha: string, confirmed: boolean) =>
  call<Picked>("git_pick_apply", { root, sha, confirmed });

/** A Git address worth saving: https, ssh or git scheme, or `user@host:path`. */
export function validRemote(url: string): boolean {
  const u = url.trim();
  if (!u || u.length > 300 || u.startsWith("-") || /\s/.test(u)) return false;
  const m = /^(?:https?|ssh|git):\/\/(.+)$/.exec(u);
  if (m) return (m[1] ?? "").includes(".") || (m[1] ?? "").startsWith("localhost");
  const [host, ...rest] = u.split(":");
  return rest.length > 0 && (host ?? "").includes("@") && (host ?? "").includes(".");
}

/** Link to a commit on the remote's web page, when the host is known. */
export function commitUrl(web: string | null, sha: string): string | null {
  return web ? `${web}/commit/${sha}` : null;
}

/** Status of a node id in a compare, for marks on the map. Files and functions share ids. */
export function statusOf(diff: GraphDiff | undefined, id: string): Change | undefined {
  if (!diff) return undefined;
  return (
    diff.functions.find((f) => f.id === id)?.status ?? diff.files.find((f) => f.id === id)?.status
  );
}

export interface Tally {
  added: number;
  removed: number;
  changed: number;
}

/** Counts of each status over files and functions. */
export function tally(list: { status: Change }[]): Tally {
  const t: Tally = { added: 0, removed: 0, changed: 0 };
  for (const x of list) t[x.status] += 1;
  return t;
}

/** Colour words for the legend; the swatches use the same variables as the boxes. */
export const LEGEND: { status: Change | "same"; word: string; hint: string }[] = [
  { status: "added", word: "Added", hint: "New in this version" },
  { status: "changed", word: "Changed", hint: "Body, signature or complexity moved" },
  { status: "removed", word: "Removed", hint: "Gone in this version, drawn as a struck box" },
  { status: "same", word: "Same", hint: "Not touched" },
];

/** One stop on the "go to changes" tour. */
export interface ChangeItem {
  /** Node id to open on the Code map. */
  id: string;
  kind: "file" | "fn";
  status: Change;
  /** What to show: a file name, or `name()`. */
  name: string;
  /** Where it lives, for functions. */
  path: string;
}

const ORDER: Record<Change, number> = { added: 0, changed: 1, removed: 2 };

/** Files first, then functions, each grouped by file; added, changed, removed within a file. */
export function changeList(diff: GraphDiff): ChangeItem[] {
  const files: ChangeItem[] = diff.files.map((f) => ({
    id: f.id,
    kind: "file",
    status: f.status,
    name: f.name.split("/").pop() ?? f.name,
    path: f.name,
  }));
  const fns: ChangeItem[] = diff.functions.map((f) => ({
    id: f.id,
    kind: "fn",
    status: f.status,
    name: `${f.name}()`,
    path: f.id.replace(/^fn:/, "").split("#")[0] ?? "",
  }));
  const by = (a: ChangeItem, b: ChangeItem) =>
    a.path.localeCompare(b.path) ||
    ORDER[a.status] - ORDER[b.status] ||
    a.name.localeCompare(b.name);
  return [...files.sort(by), ...fns.sort(by)];
}

/** Next or previous index in a list of `n`, wrapping around. */
export function step(at: number | null, dir: 1 | -1, n: number): number {
  if (n <= 0) return 0;
  if (at === null) return dir === 1 ? 0 : n - 1;
  return (at + dir + n) % n;
}
