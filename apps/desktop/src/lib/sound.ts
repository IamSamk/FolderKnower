// Soft UI sounds. Off by default; a per-viewer choice kept in localStorage.
// Tones come from the Web Audio API (no audio files): short sine blips with a slow
// attack and a long fade, so nothing clicks or snaps.

import { create } from "zustand";

const KEY = "folderknower.sounds";

function read(): boolean {
  try {
    return localStorage.getItem(KEY) === "on";
  } catch {
    return false;
  }
}

interface SoundState {
  on: boolean;
  setOn: (on: boolean) => void;
}

export const useSound = create<SoundState>((set) => ({
  on: read(),
  setOn: (on) => {
    try {
      localStorage.setItem(KEY, on ? "on" : "off");
    } catch {
      // storage can be unavailable; the choice then lasts for this session only
    }
    set({ on });
    if (on) play("on");
  },
}));

export type Cue = "on" | "open" | "close" | "tab" | "done";

/** Pitch pairs in Hz: a rising pair opens, a falling pair closes. */
const CUES: Record<Cue, [number, number]> = {
  on: [523, 784],
  open: [440, 587],
  close: [587, 440],
  tab: [494, 523],
  done: [587, 880],
};

let ctx: AudioContext | null = null;

const reduced = () =>
  typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;

export function play(cue: Cue) {
  if (!useSound.getState().on || reduced()) return;
  try {
    ctx ??= new AudioContext();
    if (ctx.state === "suspended") void ctx.resume();
    const [a, b] = CUES[cue];
    const t = ctx.currentTime;
    const gain = ctx.createGain();
    const osc = ctx.createOscillator();
    osc.type = "sine";
    osc.frequency.setValueAtTime(a, t);
    osc.frequency.exponentialRampToValueAtTime(b, t + 0.12);
    gain.gain.setValueAtTime(0.0001, t);
    gain.gain.exponentialRampToValueAtTime(0.05, t + 0.03);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.28);
    osc.connect(gain).connect(ctx.destination);
    osc.start(t);
    osc.stop(t + 0.3);
  } catch {
    // no audio device: stay silent
  }
}
