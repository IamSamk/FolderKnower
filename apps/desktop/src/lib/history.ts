// Git history: earlier versions of the open folder, analysed like the current one.
// Mirrors `ark_core::history`.

import type { SystemArchitectureGraph } from "../gen/SystemArchitectureGraph";
import { canPropose } from "./proposals";

export interface Commit {
  sha: string;
  tree: string;
  date: string;
  author: string;
  subject: string;
}

export type Change = "added" | "removed" | "changed";

export interface NodeChange {
  id: string;
  name: string;
  status: Change;
}

export interface GraphDiff {
  files: NodeChange[];
  functions: NodeChange[];
  integrityBefore: number;
  integrityAfter: number;
  gradeBefore: string;
  gradeAfter: string;
}

/** Only a real folder in the desktop app has Git history to read. */
export const canTravel = canPropose;

async function invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export async function gitLog(root: string | null, limit = 200): Promise<Commit[]> {
  if (!canTravel(root)) return [];
  return invoke<Commit[]>("git_log", { root, limit });
}

/** An earlier version's graph, and what changed from it to `now`. */
export async function graphAt(
  root: string,
  sha: string,
  now: SystemArchitectureGraph,
): Promise<{ graph: SystemArchitectureGraph; diff: GraphDiff }> {
  return invoke("graph_at", { root, sha, now });
}

/** "+2 files, ~5 functions" style counts. */
export function diffSummary(d: GraphDiff): string {
  const part = (list: NodeChange[], noun: string) => {
    const n = (s: Change) => list.filter((x) => x.status === s).length;
    const bits = [
      n("added") && `+${n("added")}`,
      n("removed") && `-${n("removed")}`,
      n("changed") && `~${n("changed")}`,
    ].filter(Boolean);
    return bits.length ? `${bits.join(" ")} ${noun}` : "";
  };
  return (
    [part(d.files, "files"), part(d.functions, "functions")].filter(Boolean).join(", ") ||
    "no code changes"
  );
}

/** A commit's integrity score (mirrors `ark_core::history::Score`). */
export interface Score {
  sha: string;
  score: number;
  grade: string;
}

/** Scores already known for these commits; instant. */
export async function gitScores(root: string | null, commits: Commit[]): Promise<Score[]> {
  if (!canTravel(root) || commits.length === 0) return [];
  return invoke<Score[]>("git_scores", { root, commits });
}

/** Score one commit, analysing its version if needed (slow the first time). */
export async function scoreAt(root: string, sha: string): Promise<Score> {
  return invoke<Score>("score_at", { root, sha });
}

/** Bar height in px for a score on the timeline; unknown scores stay a dot. */
export function scoreHeight(score: number | undefined, max = 28): number {
  if (score === undefined) return 6;
  return Math.round(6 + (Math.max(0, Math.min(100, score)) / 100) * (max - 6));
}

/** Commits still to score, newest first, so the recent past fills in first. */
export function toScore(commits: Commit[], known: Map<string, Score>): Commit[] {
  return commits.filter((c) => !known.has(c.sha)).reverse();
}
