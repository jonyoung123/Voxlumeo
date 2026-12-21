"use client";

import { useEffect } from "react";
import { createStore, useStore } from "@/core/utils/createStore";
import { blockAt, isTimed, positionAt, type FollowAnchor } from "../models/lyricTimeline";
import { navigateProgram, notify, outputsStore } from "./presentationStore";

/**
 * Optional "follow timing" for a timed song that is already live. The
 * operator starts it at the moment the current line begins (manual sync),
 * or Follow along starts it when it hears where the song is (`startFollowAt`).
 * From then on Voxlumeo moves the program to the line the LRC timing says
 * is playing. Any manual move, a different song or Stop ends it at once.
 * It never chooses a song.
 */
interface FollowState {
  anchor: FollowAnchor | null;
  /** Identifies the song being followed (content can't change under it). */
  key: string | null;
  /** The block Voxlumeo last moved to (to tell manual moves apart). */
  expected: number | null;
  /** A move is in flight; the program mirror may still show the old line. */
  moving: boolean;
  /** Follow along just moved: wait for this program revision before checking for manual moves. */
  waitFor: number | null;
}

const IDLE: FollowState = { anchor: null, key: null, expected: null, moving: false, waitFor: null };
export const followStore = createStore<FollowState>(IDLE);

const TICK_MS = 100;

function programKey(): string | null {
  const p = outputsStore.getState().program;
  return p?.content ? `${p.epoch}:${JSON.stringify(p.content.contentRef)}` : null;
}

export function useFollow() {
  return useStore(followStore, () => IDLE);
}

export function startFollow(): boolean {
  const program = outputsStore.getState().program;
  const content = program?.content;
  if (!program || !isTimed(content)) {
    notify("Follow timing needs a live song with timed (LRC) lyrics.", "warning");
    return false;
  }
  const block = content!.blocks[program.blockIndex];
  followStore.setState({
    anchor: { anchorClock: performance.now(), anchorPosition: block.startMs ?? 0, adjustMs: 0 },
    key: programKey(),
    expected: program.blockIndex,
    moving: false,
    waitFor: null,
  });
  notify(`Following timing from “${block.label}”. Any manual move stops it.`);
  return true;
}

/**
 * Follow along heard the song at `positionMs` and moved the program to
 * `blockIndex` (program `revision`): follow the timing from there, or
 * re-align if already following. Returns true when it newly started.
 */
export function startFollowAt(blockIndex: number, positionMs: number, revision: number): boolean {
  const content = outputsStore.getState().program?.content;
  if (!isTimed(content)) return false;
  const before = followStore.getState();
  followStore.setState({
    anchor: { anchorClock: performance.now(), anchorPosition: positionMs, adjustMs: before.anchor?.adjustMs ?? 0 },
    key: programKey(),
    expected: blockIndex,
    moving: false,
    waitFor: revision,
  });
  return before.anchor === null;
}

export function stopFollow(reason?: string): void {
  if (!followStore.getState().anchor) return;
  followStore.setState(IDLE);
  if (reason) notify(reason);
}

export function adjustFollow(deltaMs: number): void {
  followStore.setState((s) =>
    s.anchor ? { ...s, anchor: { ...s.anchor, adjustMs: Math.max(-10_000, Math.min(10_000, s.anchor.adjustMs + deltaMs)) } } : s,
  );
}

/** Advance once: move the program if the timing says so. Exported for tests. */
export function followTick(now: number): void {
  const state = followStore.getState();
  const program = outputsStore.getState().program;
  if (!state.anchor || state.moving) return;
  if (state.waitFor !== null) {
    if (!program || program.revision < state.waitFor) return;
    followStore.setState((s) => ({ ...s, waitFor: null }));
  }
  if (!program?.content || programKey() !== state.key) {
    stopFollow("Follow timing stopped: the song on air changed.");
    return;
  }
  if (state.expected !== null && program.blockIndex !== state.expected) {
    stopFollow("Follow timing stopped because the line was moved by hand.");
    return;
  }
  const starts = program.content.blocks.map((b) => b.startMs ?? 0);
  const target = blockAt(starts, positionAt(state.anchor, now));
  if (target !== program.blockIndex) {
    followStore.setState((s) => ({ ...s, expected: target, moving: true }));
    void navigateProgram({ direction: "to", index: target }, true).then((ok) => {
      if (!followStore.getState().anchor) return;
      followStore.setState((s) => ({ ...s, moving: false }));
      if (!ok) stopFollow("Follow timing stopped: the output did not accept the next line.");
    });
  }
}

/** Mount once in the operator root (with the program mirror). */
export function useLyricFollowDriver(): void {
  const { anchor } = useFollow();
  const active = anchor !== null;
  useEffect(() => {
    if (!active) return;
    const timer = window.setInterval(() => followTick(performance.now()), TICK_MS);
    return () => window.clearInterval(timer);
  }, [active]);
}
