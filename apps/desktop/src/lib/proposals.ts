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
  codeBefore?: string;
  codeAfter?: string;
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
  /** Calls the change adds: green arrows on the Code map. */
  newCalls?: { from: string; to: string; line: number }[];
  /** Each saved expectation, checked before and after. */
  expectations?: { text: string; before: boolean; after: boolean; reason: string }[];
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

// Change requests: Ctrl+K on a Code map box. Mirrors `ark_core::request`.

export interface Neighbor {
  id: string;
  name: string;
  proof: string;
}

/** The Code map box to ask a refinement on: the proposal's anchor, else its first
 *  changed or removed function still on the map, else its first file. */
export function refineAnchor(p: Proposal, has: (id: string) => boolean): string | null {
  if (p.anchor && has(p.anchor)) return p.anchor;
  const fn = p.functions.find((f) => f.status !== "added" && has(f.id));
  if (fn) return fn.id;
  const file = p.files.map((f) => `file:${f.path}`).find(has);
  return file ?? null;
}

export interface ChangeRequest {
  id: string;
  anchor: string;
  prompt: string;
  /** The proposal this ask refines; the answer replaces it. */
  refines?: { proposal: string; title: string };
  context: {
    name: string;
    proof: string;
    code: string;
    callers: Neighbor[];
    callees: Neighbor[];
    problems: string[];
  };
}

/** A request and the brief an agent reads (the ask plus grounded context). */
export interface RequestOut {
  request: ChangeRequest;
  brief: string;
}

export async function createRequest(
  root: string,
  graph: unknown,
  anchor: string,
  prompt: string,
  refines: string | null = null,
): Promise<RequestOut> {
  return invoke<RequestOut>("request_create", { root, graph, anchor, prompt, refines });
}

export async function listRequests(root: string | null): Promise<RequestOut[]> {
  if (!canPropose(root)) return [];
  return invoke<RequestOut[]>("requests_list", { root });
}

export async function closeRequest(root: string, id: string): Promise<boolean> {
  return invoke<boolean>("request_close", { root, id });
}
