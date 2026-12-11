// Connect FolderKnower's MCP server to an AI tool. Mirrors `ark_core::connect::Plan`.

export interface ConnectPlan {
  tool: string;
  label: string;
  /** The config file that would be written; absent for tools we only show a snippet for. */
  file?: string;
  existing: boolean;
  snippet: string;
  deepLink?: string;
  shell?: string;
  next: string;
}

export interface ConnectTool {
  id: string;
  label: string;
  /** Tools that read a config in the repository can also be set up for every project. */
  canGlobal: boolean;
  blurb: string;
}

export const CONNECT_TOOLS: ConnectTool[] = [
  { id: "claude-desktop", label: "Claude Desktop", canGlobal: false, blurb: "Your user config" },
  { id: "cursor", label: "Cursor", canGlobal: true, blurb: ".cursor/mcp.json" },
  { id: "vscode", label: "VS Code", canGlobal: true, blurb: ".vscode/mcp.json" },
  { id: "claude-code", label: "Claude Code", canGlobal: false, blurb: ".mcp.json" },
  { id: "windsurf", label: "Windsurf", canGlobal: false, blurb: "Your user config" },
  { id: "zed", label: "Zed", canGlobal: false, blurb: "Copy and paste" },
];

async function invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const connectPlan = (tool: string, root: string, global: boolean) =>
  invoke<ConnectPlan>("connect_plan", { tool, root, global });

export const connectApply = (tool: string, root: string, global: boolean) =>
  invoke<string | null>("connect_apply", { tool, root, global });

export const connectOpenLink = (url: string) => invoke<void>("connect_open_link", { url });
