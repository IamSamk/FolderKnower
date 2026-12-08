// Camera maths for the System diagram, kept free of React so it can be tested.
//
// Bug this guards against: while the view is switching (Simple/Standard/Deep, System/Flow),
// the viewport can be measured at 0x0 or a few pixels. The diagram was then "fitted" into
// that box, which collapsed it to a speck in the top-left corner and left it there.

export interface Size {
  w: number;
  h: number;
}

/** Below this the box is a mid-transition reading, not a real viewport. */
export const MIN_VIEWPORT = 120;
export const DEFAULT_VIEWPORT: Size = { w: 900, h: 600 };
/** A diagram is never fitted smaller than this; past it the user can zoom out by hand. */
export const MIN_FIT = 0.12;

export function usableSize(next: Size): boolean {
  return (
    Number.isFinite(next.w) &&
    Number.isFinite(next.h) &&
    next.w >= MIN_VIEWPORT &&
    next.h >= MIN_VIEWPORT
  );
}

/** Keep the last good size when a new reading is degenerate. */
export function nextSize(prev: Size, reading: Size): Size {
  return usableSize(reading) ? reading : prev;
}

/** Scale that fits a diagram of `w` x `h` into the viewport, never above 1 and never collapsed. */
export function fitScale(view: Size, w: number, h: number): number {
  if (!(w > 0) || !(h > 0)) return 1;
  const raw = Math.min(1, (view.w - 40) / w, (view.h - 40) / h);
  if (!Number.isFinite(raw)) return 1;
  return Math.max(MIN_FIT, raw);
}
