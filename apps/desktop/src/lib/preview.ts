// Hook for live previews of on-screen code. Another part of the app (the live UI preview) can
// register a provider that returns a picture or a local URL for a component; the Code map hover
// peek and the walkthrough show it. Without a provider they draw a sketch of the elements.

import { create } from "zustand";
import type { UiElement } from "../gen";

export type PreviewAsset =
  | { kind: "image"; src: string; alt?: string }
  | { kind: "url"; url: string };

export interface PreviewTarget {
  /** File or function id the peek is for. */
  id: string;
  fileId: string;
  elements: UiElement[];
}

export type PreviewProvider = (
  t: PreviewTarget,
) => PreviewAsset | null | Promise<PreviewAsset | null>;

export const usePreview = create<{ provider: PreviewProvider | null }>(() => ({ provider: null }));

/** Returns a function that removes the provider again. */
export function registerPreviewProvider(p: PreviewProvider): () => void {
  usePreview.setState({ provider: p });
  return () => {
    if (usePreview.getState().provider === p) usePreview.setState({ provider: null });
  };
}
