import type { PresentableContent } from "./program";

/**
 * Lyric timeline maths for the optional follow mode. Timing comes only from
 * the song's own LRC file; Voxlumeo never guesses it.
 */

/** Every block carries a start time (and they never go backwards). */
export function isTimed(content: Pick<PresentableContent, "kind" | "blocks"> | null | undefined): boolean {
  if (!content || content.kind !== "song" || content.blocks.length < 2) return false;
  let previous = -1;
  for (const block of content.blocks) {
    if (block.startMs === undefined || block.startMs < previous) return false;
    previous = block.startMs;
  }
  return true;
}

/** Index of the block playing at `positionMs` (the first block before it starts). */
export function blockAt(starts: readonly number[], positionMs: number): number {
  let index = 0;
  for (let i = 0; i < starts.length; i += 1) {
    if (starts[i] <= positionMs) index = i;
    else break;
  }
  return index;
}

export interface FollowAnchor {
  /** performance.now() when the operator synced. */
  anchorClock: number;
  /** Song position (ms) at that moment: the start of the synced block. */
  anchorPosition: number;
  /** Operator timing adjustment; positive = lyrics earlier. */
  adjustMs: number;
}

export function positionAt(anchor: FollowAnchor, now: number): number {
  return anchor.anchorPosition + (now - anchor.anchorClock) + anchor.adjustMs;
}
