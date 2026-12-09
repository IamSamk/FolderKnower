// "Where would this go?": files where a feature most likely belongs, ranked by the
// words it shares with paths, folders and function names. Mirrors `ark_core::place::Spot`.

/** `askOn` value that opens the composer to find a place instead of asking on a box. */
export const WHERE = "where:";

export interface Spot {
  file: string;
  path: string;
  near?: string;
  nearName?: string;
  score: number;
  matched: string[];
}

export async function whereWouldThisGo(graph: unknown, feature: string): Promise<Spot[]> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<Spot[]>("where_would_this_go", { graph, feature });
}

/** The box to ask on for a spot: its nearest function, else the file. */
export const spotAnchor = (s: Spot): string => s.near ?? s.file;

/** Why this spot, in words: "near login · matches login, rate". */
export function spotWhy(s: Spot): string {
  const near = s.nearName ? `near ${s.nearName} · ` : "";
  return `${near}matches ${s.matched.join(", ")}`;
}
