// Proposals inbox: changes an AI agent sent through `fknow mcp`, saved in the project
// under `.fknow/proposals/`. Mirrors `ark_core::proposal::Proposal`.

import { checkIsTauri, isDemo } from "./backend";

export type ChangeStatus = "added" | "removed" | "changed";

export interface FileChange {
  fileId: string;
  path: string;
  status: ChangeStatus;
  linesAdded: number;
  linesRemoved: number;
  syntaxErrors?: string[];
}

export interface FnChange {
  id: string;
  name: string;
  status: ChangeStatus;
  proof: string;
  cyclomaticBefore?: number;
  cyclomaticAfter?: number;
  signatureChanged?: boolean;
}

export interface AtRisk {
  caller: string;
  callee: string;
  reason: string;
}

export interface Proposal {
  id: string;
  title: string;
  intent: string;
  anchor?: string;
  base: string;
  files: FileChange[];
  functions: FnChange[];
  atRisk: AtRisk[];
  integrityBefore: number;
  integrityAfter: number;
  gradeBefore: string;
  gradeAfter: string;
}

/** Only a real folder in the desktop app can hold proposals. */
export const canPropose = (root: string | null): root is string =>
  Boolean(root) && !isDemo(root) && checkIsTauri();

async function invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export async function listProposals(root: string | null): Promise<Proposal[]> {
  if (!canPropose(root)) return [];
  return invoke<Proposal[]>("proposals_list", { root });
}

/** Writes the proposal's files; refuses if any changed since. Returns the paths touched. */
export async function acceptProposal(root: string, id: string): Promise<string[]> {
  return invoke<string[]>("proposal_accept", { root, id });
}

export async function rejectProposal(root: string, id: string): Promise<boolean> {
  return invoke<boolean>("proposal_reject", { root, id });
}
