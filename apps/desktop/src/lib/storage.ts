// Storage view data: what is in a folder, sorted like a file explorer. Types mirror
// `ark_scan::survey::Survey` (camelCase). Nothing here parses files.

import { checkIsTauri } from "./backend";

export type FileKind =
  | "code"
  | "config"
  | "doc"
  | "image"
  | "video"
  | "audio"
  | "document"
  | "archive"
  | "binary"
  | "font"
  | "model"
  | "dataset"
  | "database"
  | "design"
  | "disk"
  | "text"
  | "other";

export type Support = "codemap" | "read" | "recognised" | "detected";

export interface KindStat {
  kind: FileKind;
  files: number;
  bytes: number;
}
export interface TypeStat {
  ext: string;
  label: string;
  kind: FileKind;
  support: Support;
  files: number;
  bytes: number;
}
export interface BigFile {
  path: string;
  bytes: number;
  kind: FileKind;
  label: string;
}
export interface Tile {
  name: string;
  path: string;
  bytes: number;
  files: number;
  kind: FileKind;
  children?: Tile[];
  rest?: boolean;
}
export interface Survey {
  files: number;
  bytes: number;
  kinds: KindStat[];
  types: TypeStat[];
  largest: BigFile[];
  tree: Tile;
  skippedDirs: Record<string, number>;
  storageBytes: number;
  truncated: string | null;
}

export const KIND_ORDER: FileKind[] = [
  "code",
  "config",
  "doc",
  "image",
  "video",
  "audio",
  "document",
  "archive",
  "binary",
  "font",
  "model",
  "dataset",
  "database",
  "design",
  "disk",
  "text",
  "other",
];

export const KIND_TITLE: Record<FileKind, string> = {
  code: "Source code",
  config: "Config and manifests",
  doc: "Docs",
  image: "Images",
  video: "Video",
  audio: "Audio",
  document: "PDFs and office files",
  archive: "Archives",
  binary: "Programs and libraries",
  font: "Fonts",
  model: "AI models",
  dataset: "Datasets",
  database: "Databases",
  design: "3D, CAD and design",
  disk: "Disk images",
  text: "Plain text and logs",
  other: "Other",
};

export const SUPPORT_TITLE: Record<Support, string> = {
  codemap: "Code map",
  recognised: "Counted, not parsed yet",
  read: "Read as text",
  detected: "Detected by size",
};

export const SUPPORT_BLURB: Record<Support, string> = {
  codemap: "Parsed: code map, call graph, health checks",
  read: "Opened as text: manifests, config, docs, schemas",
  recognised: "Counted by language. No code map yet",
  detected: "Sorted and measured. The content is not opened",
};

/** Code, config and docs are what the Code map shows. Everything else is storage and assets. */
export function isStorage(k: FileKind): boolean {
  return k !== "code" && k !== "config" && k !== "doc";
}

/** Fill for a kind. Code, config and docs are quiet; storage kinds carry the colour. */
export function kindColor(k: FileKind): string {
  const i = KIND_ORDER.indexOf(k);
  const hue = Math.round((250 + i * 137.5) % 360);
  return isStorage(k) ? `oklch(${i % 2 ? 80 : 74}% 0.115 ${hue})` : `oklch(86% 0.035 ${hue})`;
}

export function human(b: number): string {
  const u = ["B", "KB", "MB", "GB", "TB"];
  let v = b;
  let i = 0;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return i === 0 ? `${b} B` : `${v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${u[i]}`;
}

const DEMO: Survey = {
  files: 1260,
  bytes: 2_140_000_000,
  storageBytes: 2_100_000_000,
  truncated: null,
  skippedDirs: { node_modules: 1, ".git": 1 },
  kinds: [
    { kind: "video", files: 14, bytes: 1_400_000_000 },
    { kind: "model", files: 2, bytes: 420_000_000 },
    { kind: "image", files: 310, bytes: 180_000_000 },
    { kind: "dataset", files: 9, bytes: 90_000_000 },
    { kind: "code", files: 700, bytes: 30_000_000 },
    { kind: "config", files: 225, bytes: 20_000_000 },
  ],
  types: [
    {
      ext: "mp4",
      label: "MP4 video",
      kind: "video",
      support: "detected",
      files: 14,
      bytes: 1_400_000_000,
    },
    {
      ext: "gguf",
      label: "GGUF model",
      kind: "model",
      support: "detected",
      files: 2,
      bytes: 420_000_000,
    },
    {
      ext: "png",
      label: "PNG image",
      kind: "image",
      support: "detected",
      files: 310,
      bytes: 180_000_000,
    },
    {
      ext: "csv",
      label: "CSV table",
      kind: "dataset",
      support: "detected",
      files: 9,
      bytes: 90_000_000,
    },
    {
      ext: "ts",
      label: "TypeScript source",
      kind: "code",
      support: "codemap",
      files: 700,
      bytes: 30_000_000,
    },
  ],
  largest: [
    { path: "media/intro.mp4", bytes: 900_000_000, kind: "video", label: "MP4 video" },
    { path: "models/tiny.gguf", bytes: 400_000_000, kind: "model", label: "GGUF model" },
  ],
  tree: {
    name: "demo",
    path: "",
    bytes: 2_140_000_000,
    files: 1260,
    kind: "video",
    children: [
      {
        name: "media",
        path: "media",
        bytes: 1_400_000_000,
        files: 14,
        kind: "video",
        children: [
          {
            name: "intro.mp4",
            path: "media/intro.mp4",
            bytes: 900_000_000,
            files: 1,
            kind: "video",
          },
          { name: "demo.mov", path: "media/demo.mov", bytes: 500_000_000, files: 1, kind: "video" },
        ],
      },
      { name: "models", path: "models", bytes: 420_000_000, files: 2, kind: "model", children: [] },
      {
        name: "assets",
        path: "assets",
        bytes: 180_000_000,
        files: 310,
        kind: "image",
        children: [],
      },
      { name: "data", path: "data", bytes: 90_000_000, files: 9, kind: "dataset", children: [] },
      { name: "src", path: "src", bytes: 50_000_000, files: 925, kind: "code", children: [] },
    ],
  },
};

/** Sort and measure every file under `path`. In a browser there is no disk, so a demo is shown. */
export async function storageSurvey(path: string): Promise<Survey> {
  if (!checkIsTauri() || path.startsWith("demo:")) return DEMO;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<Survey>("storage_survey", { path });
}
